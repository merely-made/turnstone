use crate::web_timing::now_ms;
use crate::window;
use eidetic::kept_text::{KeptBatch, KeptSummary, forget_kept_text, record_kept_pages};
use graphshell::app::GraphshellApp;
use graphshell::capture::{
    BROWSER_HISTORY_HANDLER_PREFIX, BrowserHistoryCapture, BrowserVisit, CaptureOutcome,
    ForgetMode, HistoryCapturePolicy,
};
use graphshell::local_profile::LocalProfile;
use graphshell::page_links::{
    ObservedPage, PageLinkLimits, PageLinkSummary, forget_page, keep_pages,
};
use incipit_session::access::{AccessRecord, AccessRecordFilter, query_access_records};
use muniment::IndexedDbBackend;
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::Window;

const CAPTURE_POLICY_GLOBAL: &str = "graphshellCapturePolicyJson";
const CAPTURE_VISITS_GLOBAL: &str = "graphshellInitialVisitsJson";
const KEPT_PAGES_GLOBAL: &str = "graphshellInitialKeptJson";
const HISTORY_FILTER_GLOBAL: &str = "graphshellHistoryFilterJson";
const HISTORY_FORGET_GLOBAL: &str = "graphshellHistoryForgetJson";
const LOCAL_PROFILE_GLOBAL: &str = "graphshellLocalProfileJson";
const VIEW_ROLE_GLOBAL: &str = "graphshellViewRole";
const COMMITTED_EVENT: &str = "graphshell-committed";
const GRAPHSHELL_ROOT: &str = "graphshell-view, graphshell-tree";
const CAPTURE_COMPLETE_EVENT: &str = "graphshell-capture-complete";
const CAPTURE_BATCH_EVENT: &str = "graphshell-capture-batch";
const CAPTURE_BATCH_COMPLETE_EVENT: &str = "graphshell-capture-batch-complete";
const MAX_WAITING_BATCHES: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CaptureSummary {
    pub(crate) active: bool,
    pub(crate) accepted: usize,
    pub(crate) dropped: usize,
    pub(crate) buffered: usize,
    pub(crate) kept: KeptSummary,
    pub(crate) pages: PageLinkSummary,
}

impl CaptureSummary {
    pub(crate) fn add(&mut self, other: &Self) {
        self.active |= other.active;
        self.accepted += other.accepted;
        self.dropped += other.dropped;
        self.buffered += other.buffered;
        self.kept.active |= other.kept.active;
        self.kept.kept += other.kept.kept;
        self.kept.unchanged += other.kept.unchanged;
        self.kept.refused += other.kept.refused;
        if other.kept.error.is_some() {
            self.kept.error.clone_from(&other.kept.error);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LiveCaptureBatch {
    pub(crate) batch: u64,
    pub(crate) policy: HistoryCapturePolicy,
    pub(crate) visits: Vec<BrowserVisit>,
    #[serde(default)]
    pub(crate) keep: Option<KeptBatch>,
    #[serde(default)]
    pub(crate) pages: Vec<ObservedPage>,
    #[serde(default)]
    pub(crate) page_targets: Option<usize>,
}

pub(crate) type CaptureInbox = Rc<RefCell<VecDeque<Result<LiveCaptureBatch, (u64, String)>>>>;
pub(crate) type BatchListener = Closure<dyn FnMut(web_sys::Event)>;

fn parse_batch(detail: &str) -> Result<LiveCaptureBatch, (u64, String)> {
    serde_json::from_str(detail).map_err(|error| {
        let batch = serde_json::from_str::<serde_json::Value>(detail)
            .ok()
            .and_then(|value| value.get("batch")?.as_u64())
            .unwrap_or(0);
        (batch, format!("invalid capture batch: {error}"))
    })
}

pub(crate) fn listen_for_batches(inbox: CaptureInbox) -> Result<BatchListener, String> {
    let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        let detail = js_sys::Reflect::get(&event, &JsValue::from_str("detail"))
            .ok()
            .and_then(|detail| detail.as_string())
            .unwrap_or_default();
        let mut inbox = inbox.borrow_mut();
        let parsed = match parse_batch(&detail) {
            Ok(batch) if inbox.len() >= MAX_WAITING_BATCHES => {
                Err((batch.batch, "too many capture batches waiting".into()))
            },
            parsed => parsed,
        };
        inbox.push_back(parsed);
    });
    crate::document()?
        .add_event_listener_with_callback(CAPTURE_BATCH_EVENT, listener.as_ref().unchecked_ref())
        .map_err(|_| "could not listen for capture batches".to_string())?;
    Ok(listener)
}

fn graphshell_root() -> Result<web_sys::Element, String> {
    crate::document()?
        .query_selector(GRAPHSHELL_ROOT)
        .map_err(|_| "could not look up the Graphshell root".to_string())?
        .ok_or_else(|| "the Graphshell root is not in the page".to_string())
}

fn dispatch(name: &str) -> Result<(), String> {
    let event =
        web_sys::Event::new(name).map_err(|_| format!("could not create the {name} event"))?;
    crate::document()?
        .dispatch_event(&event)
        .map_err(|_| format!("could not announce {name}"))?;
    Ok(())
}

pub(crate) fn announce_batch(
    batch: u64,
    result: &Result<CaptureSummary, String>,
) -> Result<(), String> {
    let root = graphshell_root()?;
    let summary = result.as_ref().cloned().unwrap_or_default();
    let error = result.as_ref().err().cloned().unwrap_or_default();
    for (name, value) in [
        ("data-capture-batch", batch.to_string()),
        ("data-capture-batch-error", error),
        ("data-capture-batch-accepted", summary.accepted.to_string()),
        ("data-capture-batch-dropped", summary.dropped.to_string()),
        ("data-capture-batch-buffered", summary.buffered.to_string()),
        ("data-keep-batch-kept", summary.kept.kept.to_string()),
        (
            "data-keep-batch-unchanged",
            summary.kept.unchanged.to_string(),
        ),
        ("data-keep-batch-refused", summary.kept.refused.to_string()),
        ("data-page-batch-kept", summary.pages.kept.to_string()),
        (
            "data-page-batch-unchanged",
            summary.pages.unchanged.to_string(),
        ),
        ("data-page-batch-refused", summary.pages.refused.to_string()),
        (
            "data-keep-batch-error",
            summary.kept.error.clone().unwrap_or_default(),
        ),
    ] {
        root.set_attribute(name, &value)
            .map_err(|_| format!("could not expose {name}"))?;
    }
    dispatch(CAPTURE_BATCH_COMPLETE_EVENT)
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HistoryFilterInput {
    pub(crate) start_ms: Option<u64>,
    pub(crate) end_ms: Option<u64>,
    pub(crate) persona: Option<String>,
    pub(crate) device: Option<String>,
}

impl From<HistoryFilterInput> for AccessRecordFilter {
    fn from(value: HistoryFilterInput) -> Self {
        Self {
            start_ms: value.start_ms,
            end_ms: value.end_ms,
            persona: value.persona,
            device: value.device,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryForgetInput {
    pub(crate) url: String,
    #[serde(default)]
    pub(crate) remove_object: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct HistoryControlSummary {
    pub(crate) active: bool,
    pub(crate) records: Vec<AccessRecord>,
    pub(crate) forget_attempted: bool,
    pub(crate) forgotten: usize,
    pub(crate) error: Option<String>,
}

fn global_json(window: &Window, name: &str) -> Result<Option<String>, String> {
    let value = js_sys::Reflect::get(window.as_ref(), &JsValue::from_str(name))
        .map_err(|_| format!("could not read browser global {name}"))?;
    Ok(value.as_string())
}

pub(crate) fn local_profile_input(window: &Window) -> Result<Option<LocalProfile>, String> {
    global_json(window, LOCAL_PROFILE_GLOBAL)?
        .map(|json| LocalProfile::parse(&json))
        .transpose()
}

pub(crate) fn following_input(window: &Window) -> Result<bool, String> {
    Ok(global_json(window, VIEW_ROLE_GLOBAL)?.as_deref() == Some("follower"))
}

pub(crate) fn listen_for_commits(
    requested: Rc<std::cell::Cell<bool>>,
) -> Result<BatchListener, String> {
    let listener =
        Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| requested.set(true));
    crate::document()?
        .add_event_listener_with_callback(COMMITTED_EVENT, listener.as_ref().unchecked_ref())
        .map_err(|_| "could not listen for the writer's saves".to_string())?;
    Ok(listener)
}

pub(crate) fn initial_capture_input(
    window: &Window,
) -> Result<Option<(HistoryCapturePolicy, Vec<BrowserVisit>)>, String> {
    let Some(policy_json) = global_json(window, CAPTURE_POLICY_GLOBAL)? else {
        return Ok(None);
    };
    let policy = serde_json::from_str(&policy_json)
        .map_err(|error| format!("invalid browser capture policy: {error}"))?;
    let visits_json =
        global_json(window, CAPTURE_VISITS_GLOBAL)?.unwrap_or_else(|| "[]".to_string());
    let visits = serde_json::from_str(&visits_json)
        .map_err(|error| format!("invalid browser visit batch: {error}"))?;
    Ok(Some((policy, visits)))
}

pub(crate) fn initial_kept_input(window: &Window) -> Result<Option<KeptBatch>, String> {
    global_json(window, KEPT_PAGES_GLOBAL)?
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|error| format!("invalid kept page text batch: {error}"))
        })
        .transpose()
}

pub(crate) async fn apply_capture(
    app: &mut GraphshellApp<IndexedDbBackend>,
    store: &mut IndexedDbBackend,
    held: &mut Option<BrowserHistoryCapture>,
    input: Option<(HistoryCapturePolicy, Vec<BrowserVisit>)>,
    keep: Option<KeptBatch>,
    persona: &str,
    device: &str,
    now_secs: u64,
) -> Result<CaptureSummary, String> {
    let kept = match &keep {
        Some(batch) if !batch.pages.is_empty() => record_kept_pages(&*store, batch).await,
        Some(batch) => KeptSummary {
            active: batch.policy.enabled,
            ..KeptSummary::default()
        },
        None => KeptSummary::default(),
    };
    let mut summary = apply_visits(app, store, held, input, persona, device, now_secs).await?;
    summary.kept = kept;
    Ok(summary)
}

pub(crate) async fn apply_pages(
    app: &mut GraphshellApp<IndexedDbBackend>,
    store: &IndexedDbBackend,
    policy: &HistoryCapturePolicy,
    pages: Vec<ObservedPage>,
    targets: Option<usize>,
    persona: &str,
    now_secs: u64,
) -> Result<PageLinkSummary, String> {
    let limits = targets.map_or_else(PageLinkLimits::default, |targets| PageLinkLimits {
        targets,
    });
    keep_pages(
        &mut app.host,
        store,
        policy,
        pages,
        limits,
        persona,
        now_secs,
    )
    .await
    .map_err(|error| error.to_string())
}

const WORK_BEFORE_A_BREATH_MS: f64 = 4.0;

struct Breath(Cell<f64>);

impl Default for Breath {
    fn default() -> Self {
        Self(Cell::new(now_ms()))
    }
}

impl Breath {
    async fn taken(&self) {
        if now_ms() - self.0.get() < WORK_BEFORE_A_BREATH_MS {
            return;
        }
        let turn = js_sys::Promise::new(&mut |resolve, _| {
            let Ok(channel) = web_sys::MessageChannel::new() else {
                let _ = resolve.call0(&JsValue::NULL);
                return;
            };
            channel.port1().set_onmessage(Some(&resolve));
            if channel.port2().post_message(&JsValue::NULL).is_err() {
                let _ = resolve.call0(&JsValue::NULL);
            }
        });
        let _ = JsFuture::from(turn).await;
        self.0.set(now_ms());
    }
}

async fn apply_visits(
    app: &mut GraphshellApp<IndexedDbBackend>,
    store: &mut IndexedDbBackend,
    held: &mut Option<BrowserHistoryCapture>,
    input: Option<(HistoryCapturePolicy, Vec<BrowserVisit>)>,
    persona: &str,
    device: &str,
    now_secs: u64,
) -> Result<CaptureSummary, String> {
    let Some((policy, visits)) = input else {
        return Ok(CaptureSummary::default());
    };
    let mut capture = match held.take() {
        Some(mut capture) if capture.policy().segment_size == policy.segment_size => {
            capture.set_policy(policy);
            capture
        },
        _ => BrowserHistoryCapture::load(store, policy)
            .await
            .map_err(|error| error.to_string())?,
    };
    if visits.is_empty() {
        let active = capture.policy().enabled;
        *held = Some(capture);
        return Ok(CaptureSummary {
            active,
            ..CaptureSummary::default()
        });
    }
    let breath = Breath::default();
    let outcomes = capture
        .ingest_batch_in_steps(
            &mut app.host,
            store,
            visits,
            persona,
            device,
            now_secs,
            async || breath.taken().await,
        )
        .await
        .map_err(|error| error.to_string())?;
    let active = capture.policy().enabled;
    *held = Some(capture);
    Ok(CaptureSummary {
        active,
        accepted: outcomes
            .iter()
            .filter(|outcome| matches!(outcome, CaptureOutcome::Accepted { .. }))
            .count(),
        dropped: outcomes
            .iter()
            .filter(|outcome| matches!(outcome, CaptureOutcome::Dropped(_)))
            .count(),
        buffered: outcomes
            .iter()
            .filter(|outcome| matches!(outcome, CaptureOutcome::Buffered { .. }))
            .count(),
        kept: KeptSummary::default(),
        pages: PageLinkSummary::default(),
    })
}

pub(crate) async fn store_changes(
    app: &mut GraphshellApp<IndexedDbBackend>,
    now_secs: u64,
) -> Result<(), String> {
    app.host
        .persist(now_secs)
        .await
        .map_err(|error| error.to_string())?;
    let breath = Breath::default();
    if let Err(error) = app
        .host
        .checkpoint_ahead(async || breath.taken().await)
        .await
    {
        web_sys::console::warn_1(&format!("checkpoint not written ahead: {error}").into());
    }
    Ok(())
}

pub(crate) fn announce_capture(summary: CaptureSummary) -> Result<(), String> {
    let root = graphshell_root()?;
    for (name, count) in [
        ("data-capture-accepted", summary.accepted),
        ("data-capture-dropped", summary.dropped),
        ("data-capture-buffered", summary.buffered),
        ("data-keep-kept", summary.kept.kept),
        ("data-keep-unchanged", summary.kept.unchanged),
        ("data-keep-refused", summary.kept.refused),
    ] {
        root.set_attribute(name, &count.to_string())
            .map_err(|_| format!("could not expose {name}"))?;
    }
    root.set_attribute(
        "data-keep-error",
        summary.kept.error.as_deref().unwrap_or_default(),
    )
    .map_err(|_| "could not expose data-keep-error".to_string())?;
    dispatch(CAPTURE_COMPLETE_EVENT)
}

pub(crate) fn history_control_input(
    window: &Window,
) -> Result<Option<(AccessRecordFilter, Option<HistoryForgetInput>)>, String> {
    let Some(filter_json) = global_json(window, HISTORY_FILTER_GLOBAL)? else {
        return Ok(None);
    };
    let filter: HistoryFilterInput = serde_json::from_str(&filter_json)
        .map_err(|error| format!("invalid history authority filter: {error}"))?;
    let forget = global_json(window, HISTORY_FORGET_GLOBAL)?
        .map(|json| {
            serde_json::from_str(&json)
                .map_err(|error| format!("invalid history forget request: {error}"))
        })
        .transpose()?;
    Ok(Some((filter.into(), forget)))
}

pub(crate) async fn apply_history_controls(
    app: &mut GraphshellApp<IndexedDbBackend>,
    store: &mut IndexedDbBackend,
    policy: HistoryCapturePolicy,
    persona: &str,
    now_secs: u64,
) -> HistoryControlSummary {
    let browser_window = match window() {
        Ok(window) => window,
        Err(error) => {
            return HistoryControlSummary {
                active: true,
                error: Some(error),
                ..HistoryControlSummary::default()
            };
        },
    };
    let input = match history_control_input(&browser_window) {
        Ok(input) => input,
        Err(error) => {
            return HistoryControlSummary {
                active: true,
                error: Some(error),
                ..HistoryControlSummary::default()
            };
        },
    };
    let Some((filter, forget)) = input else {
        return HistoryControlSummary::default();
    };
    apply_history_request(app, store, policy, persona, now_secs, filter, forget).await
}

pub(crate) async fn apply_history_request(
    app: &mut GraphshellApp<IndexedDbBackend>,
    store: &mut IndexedDbBackend,
    policy: HistoryCapturePolicy,
    persona: &str,
    now_secs: u64,
    filter: AccessRecordFilter,
    forget: Option<HistoryForgetInput>,
) -> HistoryControlSummary {
    let mut summary = HistoryControlSummary {
        active: true,
        forget_attempted: forget.is_some(),
        ..HistoryControlSummary::default()
    };
    if let Some(forget) = forget
        .as_ref()
        .filter(|forget| graphshell::smolweb::reads(&forget.url))
    {
        let result = graphshell::smolweb::forget_read(
            &mut app.host,
            store,
            &forget.url,
            forget.remove_object,
            persona,
            now_secs,
        )
        .await;
        match result {
            Ok(found) => summary.forgotten = usize::from(found),
            Err(error) => summary.error = Some(error.to_string()),
        }
    } else if let Some(forget) = forget
        .as_ref()
        .filter(|forget| graphshell::signed_clip::reads(&forget.url))
    {
        let result = graphshell::signed_clip::forget_clip(
            &mut app.host,
            store,
            &forget.url,
            forget.remove_object,
            persona,
            now_secs,
        )
        .await;
        match result {
            Ok(found) => summary.forgotten = usize::from(found),
            Err(error) => summary.error = Some(error.to_string()),
        }
    } else if let Some(forget) = forget {
        let mode = if forget.remove_object {
            ForgetMode::RemoveCapturedObject
        } else {
            ForgetMode::HistoryOnly
        };
        let result = async {
            let remove = forget.remove_object;
            let pages = usize::from(
                forget_page(
                    &mut app.host,
                    store,
                    &policy,
                    &forget.url,
                    remove,
                    persona,
                    now_secs,
                )
                .await?,
            );
            let mut capture = BrowserHistoryCapture::load(store, policy).await?;
            capture
                .forget_url(&mut app.host, store, &forget.url, mode, now_secs)
                .await
                .map(|traces| traces + pages)
        }
        .await;
        if result.is_ok()
            && let Err(error) = forget_kept_text(&*store, &forget.url).await
        {
            summary.error = Some(error);
        }
        match result {
            Ok(forgotten) => summary.forgotten = forgotten,
            Err(error) => summary.error = Some(error.to_string()),
        }
    }
    if summary.error.is_none() {
        match query_access_records(store, &filter).await {
            Ok(records) => {
                summary.records = records
                    .into_iter()
                    .filter(|record| record.handler.starts_with(BROWSER_HISTORY_HANDLER_PREFIX))
                    .collect();
            },
            Err(error) => summary.error = Some(error.to_string()),
        }
    }
    summary
}
