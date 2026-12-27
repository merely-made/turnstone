use std::cell::{Cell, RefCell};
use std::rc::Rc;

use chirograph::{CapabilityProfile, PresentationCapability};
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::StreamExt;
use graphshell::webrtc_browser::{
    BrowserFrames, BrowserInitiatorConfig, BrowserJoin, BrowserSession, BrowserWriter,
    HandshakeLimits, InMemoryProvider, InviteV1, RetiredSession, SignedDelegationCertificate,
};
use graphshell_client::RemoteSession;
use js_sys::{Array, Function, Promise};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Request, RequestInit, RequestMode, Response};

#[cfg(feature = "product")]
pub(crate) mod temporary;
pub(crate) fn remote_profile() -> CapabilityProfile {
    CapabilityProfile::new([
        PresentationCapability::PortableCard,
        PresentationCapability::Image,
        PresentationCapability::NativeGlyph,
    ])
}

const GATHER_TIMEOUT_MS: i32 = 3_000;

pub(crate) struct Transport {
    outbox: UnboundedSender<Vec<u8>>,
    writer: BrowserWriter,
    pub(crate) subject: String,
    pub(crate) session_id: String,
    shared_link: [u8; 16],
    signal_url: String,
    invite_fragment: String,
}

pub(crate) struct LiveRemote {
    pub(crate) session: RemoteSession,
    pub(crate) transport: Transport,
}

impl LiveRemote {
    pub(crate) fn send_items(
        &mut self,
        items: impl IntoIterator<Item = Vec<u8>>,
    ) -> Result<(), String> {
        for item in items {
            self.transport
                .outbox
                .unbounded_send(item)
                .map_err(|_| "The resident route writer is gone.".to_string())?;
        }
        Ok(())
    }
    pub(crate) fn flush(&mut self) {
        for item in self.session.take_outgoing() {
            if self.transport.outbox.unbounded_send(item).is_err() {
                self.session.link_failed("the session writer is gone");
                self.transport.writer.close();
                break;
            }
        }
    }
}

pub(crate) trait RemoteHost: 'static {
    fn live(&mut self) -> Option<&mut LiveRemote>;
    fn adopt(&mut self, live: LiveRemote);
    fn pre_join(&mut self, status: &str);
    fn join_failed(&mut self, error: String);
    fn changed(&mut self);
    fn received(&mut self, item: &[u8]) {
        if let Some(live) = self.live() {
            live.session.on_item(item);
        }
    }
    fn stream_closed(&mut self, reason: Option<String>) {
        if let Some(live) = self.live() {
            match reason {
                Some(reason) => live.session.link_failed(reason),
                None => live.session.channel_closed(),
            }
        }
    }
    fn rejoined(&mut self) {
        if let Some(live) = self.live() {
            live.session.rejoined();
        }
    }
}

pub(crate) fn connect<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite: Option<String>,
) {
    connect_as(state, signal_url, invite, None, false);
}

#[cfg(feature = "product")]
pub(crate) fn connect_parts<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite: String,
    guest: bool,
) {
    connect_as(state, signal_url, Some(invite), None, guest);
}

pub(crate) fn connect_querying<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite: Option<String>,
    query: String,
) {
    connect_as(state, signal_url, invite, Some(query), false);
}

fn connect_as<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite: Option<String>,
    query: Option<String>,
    _guest: bool,
) {
    {
        let mut host = state.borrow_mut();
        host.pre_join("joining");
        host.changed();
    }
    spawn_local(async move {
        if let Err(error) = join(state.clone(), signal_url, invite, query, _guest).await {
            let mut host = state.borrow_mut();
            host.join_failed(error);
            host.changed();
        }
    });
}

async fn join<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite: Option<String>,
    query: Option<String>,
    _guest: bool,
) -> Result<(), String> {
    let status = |text: &str| {
        let mut host = state.borrow_mut();
        host.pre_join(text);
        host.changed();
    };
    let fragment = match invite {
        Some(fragment) if !fragment.trim().is_empty() => fragment,
        _ => {
            status("fetching the invite");
            http("GET", &format!("{signal_url}/invite"), None)
                .await
                .map_err(|error| format!("GET /invite: {error}"))?
        },
    };
    let invite_fragment = fragment.trim().to_string();
    let invite = InviteV1::parse_fragment(&invite_fragment)
        .map_err(|error| format!("invite fragment: {error}"))?;
    status("building the peer connection");
    let mut browser_join =
        BrowserJoin::new(BrowserInitiatorConfig::default()).map_err(|error| error.to_string())?;
    let answer = offer_and_signal(&mut browser_join, &signal_url, &status).await?;
    status("joining: challenge, redemption, admission");
    let limits = HandshakeLimits::default().clamped();
    #[cfg(feature = "product")]
    let session =
        if let Some(identity) = temporary::for_invitation(&signal_url, &invite_fragment, _guest)? {
            let session = match identity.resume.clone() {
                Some(prior) => {
                    browser_join
                        .complete_rejoin(&answer, &invite, identity.provider(), prior, &limits)
                        .await
                },
                None => {
                    browser_join
                        .complete_as(&answer, &invite, &limits, identity.provider())
                        .await
                },
            }
            .map_err(|error| format!("Guest admission refused: {error}"))?;
            identity.remember(&session)?;
            session
        } else {
            browser_join
                .complete(&answer, &invite, &limits)
                .await
                .map_err(|error| format!("join refused: {error}"))?
        };
    #[cfg(not(feature = "product"))]
    let session = browser_join
        .complete(&answer, &invite, &limits)
        .await
        .map_err(|error| format!("join refused: {error}"))?;
    let subject = session.subject_hex();
    let session_id = hex(&session.joined.session_id);
    let writer = session.writer();
    let (outbox, inbox) = unbounded::<Vec<u8>>();
    {
        let mut host = state.borrow_mut();
        host.adopt(LiveRemote {
            session: match query {
                Some(query) => RemoteSession::querying(remote_profile(), query),
                None => RemoteSession::new(remote_profile()),
            },
            transport: Transport {
                outbox,
                writer: writer.clone(),
                subject,
                session_id,
                shared_link: session.joined.shared_link,
                signal_url,
                invite_fragment,
            },
        });
        if let Some(live) = host.live() {
            live.session.joined();
        }
        host.changed();
    }
    spawn_pumps(state, session, writer, inbox);
    Ok(())
}

fn spawn_pumps<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    mut session: BrowserSession,
    writer: BrowserWriter,
    mut inbox: UnboundedReceiver<Vec<u8>>,
) {
    let channel_open = Rc::new(Cell::new(true));
    let sender_open = channel_open.clone();
    let send_state = Rc::downgrade(&state);
    let send_link = session.joined.shared_link;
    spawn_local(async move {
        while let Some(item) = inbox.next().await {
            if !sender_open.get() {
                break;
            }
            if let Err(error) = writer.send_item(&item).await {
                if sender_open.replace(false)
                    && let Some(state) = send_state.upgrade()
                {
                    let mut host = state.borrow_mut();
                    if host
                        .live()
                        .is_some_and(|live| live.transport.shared_link == send_link)
                    {
                        host.stream_closed(Some(format!("send: {error}")));
                        host.changed();
                    }
                }
                writer.close();
                break;
            }
        }
    });

    spawn_local(async move {
        loop {
            if !channel_open.get() {
                break;
            }
            let read = session.next_item().await;
            if !channel_open.get() {
                break;
            }
            let mut host = state.borrow_mut();
            let done = match read {
                Ok(Some(item)) => {
                    host.received(&item);
                    false
                },
                Ok(None) => {
                    if channel_open.replace(false) {
                        host.stream_closed(None);
                    }
                    true
                },
                Err(error) => {
                    if channel_open.replace(false) {
                        host.stream_closed(Some(format!("recv: {error}")));
                    }
                    true
                },
            };
            host.changed();
            if done {
                break;
            }
        }
        let retired = session.retire();
        #[cfg(feature = "product")]
        if temporary::discarded(&retired.joined.shared_link) {
            PARKED.with(|parked| parked.borrow_mut().push(retired.frames));
            return;
        }
        RETIRED.with(|parked| parked.borrow_mut().push(retired));
    });
}

pub(crate) fn disconnect<H: RemoteHost>(host: &mut H) -> Result<(), String> {
    let live = host.live().ok_or("Failed · no WebRTC link to disconnect")?;
    live.session.disconnect();
    live.transport.writer.close();
    Ok(())
}

pub(crate) fn reconnect<H: RemoteHost>(state: Rc<RefCell<H>>, host: &mut H) -> Result<(), String> {
    let live = host.live().ok_or("Failed · no WebRTC link to reconnect")?;
    let signal_url = live.transport.signal_url.clone();
    let invite = live.transport.invite_fragment.clone();
    let retired = RETIRED
        .with(|parked| {
            let mut items = parked.borrow_mut();
            let index = items
                .iter()
                .position(|p| p.joined.shared_link == live.transport.shared_link)?;
            Some(items.swap_remove(index))
        })
        .ok_or("Failed · no retired session to rejoin as")?;
    PARKED.with(|parked| parked.borrow_mut().push(retired.frames));
    live.session.reconnecting();
    spawn_local(async move {
        let result = rejoin(
            state.clone(),
            signal_url,
            invite,
            retired.ephemeral,
            retired.joined.delegation,
        )
        .await;
        if let Err(error) = result {
            let mut host = state.borrow_mut();
            if let Some(live) = host.live() {
                live.session.link_failed(error);
            }
            host.changed();
        }
    });
    Ok(())
}

pub(crate) fn nudge<H: RemoteHost>(state: Rc<RefCell<H>>, host: &mut H) -> Result<(), String> {
    let live = host.live().ok_or("Failed · no WebRTC link to nudge")?;
    let signal_url = live.transport.signal_url.clone();
    live.session.nudging();
    spawn_local(async move {
        let result = http("POST", &format!("{signal_url}/nudge"), Some("")).await;
        let mut host = state.borrow_mut();
        if let Some(live) = host.live() {
            live.session.nudged(result);
        }
        host.changed();
    });
    Ok(())
}

async fn rejoin<H: RemoteHost>(
    state: Rc<RefCell<H>>,
    signal_url: String,
    invite_fragment: String,
    ephemeral: InMemoryProvider,
    delegation: SignedDelegationCertificate,
) -> Result<(), String> {
    let status = |text: &str| {
        let mut host = state.borrow_mut();
        if let Some(live) = host.live() {
            live.session.set_status(text);
        }
        host.changed();
    };
    let invite = InviteV1::parse_fragment(&invite_fragment)
        .map_err(|error| format!("invite fragment: {error}"))?;
    status("building the peer connection");
    let mut browser_join =
        BrowserJoin::new(BrowserInitiatorConfig::default()).map_err(|error| error.to_string())?;
    let answer = offer_and_signal(&mut browser_join, &signal_url, &status).await?;
    status("rejoining: challenge, admission");
    let session = browser_join
        .complete_rejoin(
            &answer,
            &invite,
            ephemeral,
            delegation,
            &HandshakeLimits::default().clamped(),
        )
        .await
        .map_err(|error| format!("rejoin refused: {error}"))?;
    let session_id = hex(&session.joined.session_id);
    let writer = session.writer();
    let (outbox, inbox) = unbounded::<Vec<u8>>();
    {
        let mut host = state.borrow_mut();
        let live = host.live().ok_or("the link went away during the rejoin")?;
        live.transport.outbox = outbox;
        live.transport.writer = writer.clone();
        live.transport.session_id = session_id;
        #[cfg(feature = "product")]
        temporary::rejoined(live.transport.shared_link, &session)?;
        live.transport.shared_link = session.joined.shared_link;
        host.rejoined();
        host.changed();
    }
    spawn_pumps(state, session, writer, inbox);
    Ok(())
}

thread_local! {
    static RETIRED: RefCell<Vec<RetiredSession>> = const { RefCell::new(Vec::new()) };
    static PARKED: RefCell<Vec<BrowserFrames>> = const { RefCell::new(Vec::new()) };
}

async fn offer_and_signal(
    join: &mut BrowserJoin,
    signal_url: &str,
    status: &dyn Fn(&str),
) -> Result<String, String> {
    let candidates: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let (gathered, finish) = resolver();
    {
        let candidates = candidates.clone();
        join.initiator()
            .on_local_ice_candidate(move |candidate| match candidate {
                Some(candidate) => {
                    if candidate_is_usable(&candidate.candidate) {
                        candidates.borrow_mut().push(candidate.candidate);
                    }
                },
                None => {
                    let _ = finish.call0(&JsValue::NULL);
                },
            });
    }
    status("creating the offer");
    let offer = join
        .create_offer()
        .await
        .map_err(|error| format!("create_offer: {error}"))?;
    status("gathering ICE candidates");
    let race = Array::new();
    race.push(&gathered);
    race.push(&JsValue::from(timeout(GATHER_TIMEOUT_MS)?));
    JsFuture::from(Promise::race(&JsValue::from(race)))
        .await
        .map_err(|error| describe(&error))?;
    let full_offer = offer_with_candidates(&offer, &candidates.borrow());
    status("posting the offer");
    http("POST", &format!("{signal_url}/offer"), Some(&full_offer))
        .await
        .map_err(|error| format!("POST /offer: {error}"))
}

fn candidate_is_usable(candidate: &str) -> bool {
    let fields: Vec<&str> = candidate.split_whitespace().collect();
    if fields.len() < 6 || !fields[2].eq_ignore_ascii_case("udp") {
        return false;
    }
    let address = fields[4];
    !address.to_ascii_lowercase().ends_with(".local") && address.parse::<std::net::IpAddr>().is_ok()
}

fn offer_with_candidates(offer: &str, candidates: &[String]) -> String {
    let mut sdp = offer.to_owned();
    if !sdp.ends_with('\n') {
        sdp.push_str("\r\n");
    }
    for candidate in candidates {
        sdp.push_str("a=");
        sdp.push_str(candidate);
        sdp.push_str("\r\n");
    }
    sdp
}

fn resolver() -> (Promise, Function) {
    let mut slot: Option<Function> = None;
    let promise = Promise::new(&mut |resolve, _reject| slot = Some(resolve));
    (
        promise,
        slot.expect("a Promise executor runs synchronously"),
    )
}

fn timeout(ms: i32) -> Result<Promise, String> {
    let window = web_sys::window().ok_or("no window")?;
    Ok(Promise::new(&mut |resolve, _reject| {
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    }))
}

pub(crate) async fn http(method: &str, url: &str, body: Option<&str>) -> Result<String, String> {
    let init = RequestInit::new();
    init.set_method(method);
    init.set_mode(RequestMode::Cors);
    if let Some(body) = body {
        init.set_body(&JsValue::from_str(body));
    }
    let request = Request::new_with_str_and_init(url, &init).map_err(|error| describe(&error))?;
    if body.is_some() {
        request
            .headers()
            .set("content-type", "text/plain")
            .map_err(|error| describe(&error))?;
    }
    let window = web_sys::window().ok_or("no window")?;
    let response: Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|error| describe(&error))?
        .dyn_into()
        .map_err(|_| "fetch returned no Response".to_string())?;
    let text = JsFuture::from(response.text().map_err(|error| describe(&error))?)
        .await
        .map_err(|error| describe(&error))?
        .as_string()
        .unwrap_or_default();
    if !response.ok() {
        return Err(format!(
            "{} {}: {text}",
            response.status(),
            response.status_text()
        ));
    }
    Ok(text)
}

fn describe(value: &JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            value
                .dyn_ref::<js_sys::Error>()
                .map(|error| String::from(error.message()))
        })
        .unwrap_or_else(|| format!("{value:?}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
