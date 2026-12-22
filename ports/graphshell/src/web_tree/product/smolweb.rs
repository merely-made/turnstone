use std::collections::VecDeque;

use super::*;
use cambium::{button, el};
use graphshell::smolweb::{
    GatewayRead, ReadPlan, Reply, SearchService, Services, Skipped, Step, answered_address,
    keep_read, read_route, readable,
};
use page_load::wire::Outcome;
use page_load::{FetchRequestId, PageLoad, next_fetch_request_id};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::JsFuture;

const SERVICES_KEY: &str = "graphshell.smolweb.services.v1";
const BUNDLED: &str = include_str!("../../../web/extension/smolweb-services.toml");
const GATEWAY_WAIT_MS: i32 = 30_000;

type Inbox = Rc<RefCell<VecDeque<(FetchRequestId, Reply)>>>;

struct Asking {
    request: FetchRequestId,
    plan: Option<ReadPlan>,
    address: String,
    gateway: String,
    from: Option<Uuid>,
    abort: web_sys::AbortController,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.abort.abort();
        if let Some((timer, _)) = &self.timer
            && let Some(window) = web_sys::window()
        {
            window.clear_timeout_with_handle(*timer);
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
enum Notice {
    #[default]
    None,
    Prompt {
        address: String,
        prompt: String,
    },
    Message(String),
}

#[derive(Default)]
pub(super) struct Smolweb {
    load: PageLoad,
    asking: Option<Asking>,
    inbox: Inbox,
    waiting_to_keep: Option<(Box<GatewayRead>, Option<Uuid>)>,
    keeping: bool,
    opened: Option<Uuid>,
    notice: Notice,
    last_gateway: Option<String>,
}

impl Smolweb {
    pub(super) fn ready(&self) -> bool {
        !self.inbox.borrow().is_empty() || self.waiting_to_keep.is_some() || self.opened.is_some()
    }

    fn quiet(&mut self) {
        self.load.stop_active();
        self.asking = None;
        self.waiting_to_keep = None;
        self.notice = Notice::None;
    }
}

pub(in crate::web_tree) fn services() -> Result<Services, String> {
    let own = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(SERVICES_KEY).ok().flatten());
    match own {
        Some(text) => Services::parse(&text)
            .map_err(|error| format!("Your Gemini services list could not be read: {error}")),
        None => Services::parse(BUNDLED),
    }
}

pub(in crate::web_tree) fn searches() -> Vec<SearchService> {
    services().map(|services| services.searches).unwrap_or_default()
}

#[wasm_bindgen]
pub fn check_smolweb_services(text: &str) -> Option<String> {
    Services::parse(text).err()
}

fn gave_no_answer(skipped: &[Skipped]) -> String {
    if skipped.is_empty() {
        return "No gateway is set up, so Gemini pages cannot be read here.".into();
    }
    let reasons: Vec<_> = skipped
        .iter()
        .map(|skipped| format!("{}: {}", skipped.gateway, skipped.problem))
        .collect();
    format!("No gateway could read this page. {}", reasons.join(". "))
}

fn js_error(error: wasm_bindgen::JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map_or_else(|| "the connection failed".into(), |error| error.message().into())
}

async fn fetch(
    url: &str,
    body: &[u8],
    max_bytes: usize,
    signal: &web_sys::AbortSignal,
) -> Result<Reply, String> {
    let options = web_sys::RequestInit::new();
    options.set_method("POST");
    options.set_mode(web_sys::RequestMode::Cors);
    options.set_credentials(web_sys::RequestCredentials::Omit);
    options.set_cache(web_sys::RequestCache::NoStore);
    options.set_redirect(web_sys::RequestRedirect::Error);
    options.set_referrer_policy(web_sys::ReferrerPolicy::NoReferrer);
    options.set_signal(Some(signal));
    options.set_body(&js_sys::Uint8Array::from(body));
    let window = web_sys::window().ok_or("no browser window")?;
    let response = JsFuture::from(window.fetch_with_str_and_init(url, &options))
        .await
        .map_err(js_error)?
        .dyn_into::<web_sys::Response>()
        .map_err(js_error)?;
    let status = response.status();
    if status != 200 {
        return Ok(Reply::Bytes {
            status,
            bytes: Vec::new(),
        });
    }
    let reader = response
        .body()
        .ok_or("the answer is empty")?
        .get_reader()
        .dyn_into::<web_sys::ReadableStreamDefaultReader>()
        .map_err(|_| "the answer cannot be read")?;
    let mut bytes = Vec::new();
    loop {
        let part = JsFuture::from(reader.read()).await.map_err(js_error)?;
        let field = |name: &str| js_sys::Reflect::get(&part, &name.into()).map_err(js_error);
        if field("done")?.is_truthy() {
            break;
        }
        let chunk = js_sys::Uint8Array::new(&field("value")?);
        if bytes.len() + chunk.length() as usize > max_bytes {
            return Err("the answer is over the size limit".into());
        }
        bytes.extend(chunk.to_vec());
    }
    Ok(Reply::Bytes { status, bytes })
}

impl SavedProduct {
    pub(in crate::web_tree) fn can_read_smolweb(&self) -> bool {
        !self.following()
    }

    pub(in crate::web_tree) fn read_smolweb(&mut self, address: &str, from: Option<Uuid>) {
        self.smolweb.quiet();
        if self.following() {
            self.smolweb.notice =
                Notice::Message("Gemini pages open in the view that edits this workspace.".into());
            return;
        }
        let plan = services()
            .and_then(|services| ReadPlan::new(address, &services, self.smolweb.last_gateway.as_deref()));
        match plan {
            Ok(mut plan) => {
                let step = plan.start();
                self.take_smolweb_step(step, plan, address.to_owned(), from);
            },
            Err(error) => self.smolweb.notice = Notice::Message(error),
        }
    }

    pub(in crate::web_tree) fn answer_smolweb(&mut self, text: &str) {
        let Notice::Prompt { address, .. } = &self.smolweb.notice else {
            return;
        };
        match answered_address(address, text) {
            Ok(address) => self.read_smolweb(&address, None),
            Err(error) => self.smolweb.notice = Notice::Message(error),
        }
    }

    pub(in crate::web_tree) fn stop_smolweb(&mut self) {
        self.smolweb.quiet();
        self.smolweb.notice = Notice::Message("Stopped.".into());
    }

    pub(in crate::web_tree) fn dismiss_smolweb(&mut self) {
        self.smolweb.notice = Notice::None;
    }

    pub(in crate::web_tree) fn smolweb_prompt(&self) -> Option<&str> {
        match &self.smolweb.notice {
            Notice::Prompt { prompt, .. } => Some(prompt),
            _ => None,
        }
    }

    pub(in crate::web_tree) fn opened_smolweb(&self) -> bool {
        self.smolweb.opened.is_some()
    }

    pub(in crate::web_tree) fn take_opened_smolweb(&mut self) -> Option<Uuid> {
        self.smolweb.opened.take()
    }

    fn take_smolweb_step(
        &mut self,
        step: Step,
        plan: ReadPlan,
        address: String,
        from: Option<Uuid>,
    ) {
        match step {
            Step::Ask(gateway) => {
                let started = gateway.read_url().and_then(|url| {
                    let abort = web_sys::AbortController::new()
                        .map_err(|_| "This browser cannot stop a read")?;
                    Ok((url, abort))
                });
                let (url, abort) = match started {
                    Ok(started) => started,
                    Err(error) => {
                        self.smolweb.notice = Notice::Message(error);
                        return;
                    },
                };
                let request = next_fetch_request_id();
                self.smolweb.load.begin(request);
                let (body, limit, signal) = (plan.body(), plan.max_answer_bytes(), abort.signal());
                let inbox = self.smolweb.inbox.clone();
                self.spawn_storage_task(async move {
                    let reply = fetch(&url, &body, limit, &signal)
                        .await
                        .unwrap_or_else(Reply::Unreachable);
                    inbox.borrow_mut().push_back((request, reply));
                });
                let stop = abort.clone();
                let expire = Closure::<dyn FnMut()>::new(move || stop.abort());
                let timer = web_sys::window().and_then(|window| {
                    window
                        .set_timeout_with_callback_and_timeout_and_arguments_0(
                            expire.as_ref().unchecked_ref(),
                            GATEWAY_WAIT_MS,
                        )
                        .ok()
                });
                self.smolweb.asking = Some(Asking {
                    request,
                    plan: Some(plan),
                    address,
                    gateway: gateway.name,
                    from,
                    abort,
                    timer: timer.map(|timer| (timer, expire)),
                });
            },
            Step::NoGateway(skipped) => {
                self.smolweb.notice = Notice::Message(gave_no_answer(&skipped));
            },
            Step::Read(read) => {
                self.smolweb.last_gateway = Some(read.gateway.endpoint.clone());
                self.settle_smolweb(read, from);
            },
        }
    }

    fn settle_smolweb(&mut self, read: Box<GatewayRead>, from: Option<Uuid>) {
        let gateway = &read.gateway.name;
        let site = |status: &Option<u8>| {
            status.map_or_else(String::new, |status| format!(" (status {status})"))
        };
        self.smolweb.notice = match &read.answer.head.outcome {
            Outcome::Document { .. } => match readable(&read) {
                Ok(()) => {
                    self.smolweb.waiting_to_keep = Some((read, from));
                    Notice::None
                },
                Err(error) => Notice::Message(error),
            },
            Outcome::InputRequired {
                sensitive: true, ..
            } => Notice::Message(format!(
                "The site asks for a private answer. {gateway} would see it, so it was not asked for here."
            )),
            Outcome::InputRequired { prompt, .. } => Notice::Prompt {
                address: read.answer.head.final_url.clone(),
                prompt: prompt.clone(),
            },
            Outcome::CertificateRequired { status, .. } => Notice::Message(format!(
                "The site asks for a personal certificate{}. That is not sent through a shared gateway.",
                site(status)
            )),
            Outcome::CertificateChanged { target, .. } => Notice::Message(format!(
                "{gateway} saw a different certificate for {target} than before, so it did not read the page."
            )),
            Outcome::OriginFailed { message, status } => {
                Notice::Message(format!("The site could not answer{}: {message}", site(status)))
            },
            Outcome::GatewayRefused { message, .. } => {
                Notice::Message(format!("{gateway} would not read this: {message}"))
            },
            Outcome::GatewayFailed { message } => {
                Notice::Message(format!("{gateway} failed: {message}"))
            },
        };
    }

    pub(super) fn poll_smolweb(&mut self) -> bool {
        let mut changed = false;
        loop {
            let Some((request, reply)) = self.smolweb.inbox.borrow_mut().pop_front() else {
                break;
            };
            if !self.smolweb.load.finish(request) {
                continue;
            }
            let Some(mut asking) = self
                .smolweb
                .asking
                .take_if(|asking| asking.request == request)
            else {
                continue;
            };
            let Some(mut plan) = asking.plan.take() else {
                continue;
            };
            let step = plan.receive(reply);
            let (address, from) = (asking.address.clone(), asking.from);
            drop(asking);
            self.take_smolweb_step(step, plan, address, from);
            changed = true;
        }
        changed | self.start_keeping_smolweb()
    }

    fn start_keeping_smolweb(&mut self) -> bool {
        if self.smolweb.waiting_to_keep.is_none() || self.selection_locked() || self.app.is_none() {
            return false;
        }
        let (Some((read, from)), Some(mut app)) =
            (self.smolweb.waiting_to_keep.take(), self.app.take())
        else {
            return false;
        };
        self.saving = true;
        self.smolweb.keeping = true;
        self.save_state = "saving";
        self.status = "Saving the page…".into();
        let (completed, clip_member) = (self.completed.clone(), self.clip_member.clone());
        self.spawn_storage_task(async move {
            let result = async {
                let store = app.host.store();
                let persona = app.host.selected_persona().persona.clone();
                let member = keep_read(
                    &mut app.host,
                    &store,
                    &read,
                    from,
                    &persona,
                    js_sys::Date::now() as u64,
                )
                .await
                .map_err(|error| error.to_string())?;
                clip_member.set(Some(member));
                persist_intake(&mut app, member, now_secs()).await
            }
            .await;
            *completed.borrow_mut() = Some((app, CompletedEdit::Intake, result));
        });
        true
    }

    pub(super) fn finish_keeping_smolweb(&mut self, result: Result<Uuid, &String>) {
        if !std::mem::take(&mut self.smolweb.keeping) {
            return;
        }
        match result {
            Ok(member) => self.smolweb.opened = Some(member),
            Err(error) => {
                self.smolweb.notice = Notice::Message(format!("The page was not saved: {error}"));
            },
        }
    }
}

pub(in crate::web_tree) fn status(page: &TreePage) -> Option<Child> {
    let smolweb = &page.product.as_ref()?.smolweb;
    if let Some(asking) = &smolweb.asking {
        return Some(Box::new(
            el(
                "div",
                (
                    el(
                        "p",
                        format!("Reading {} through {}…", asking.address, asking.gateway),
                    )
                    .attr("role", "status"),
                    button("Stop", |page: &mut TreePage, _| {
                        if let Some(product) = &mut page.product {
                            product.stop_smolweb();
                        }
                        page.shared.dirty.set(true);
                    }),
                ),
            )
            .attr("class", "smolweb-status"),
        ));
    }
    let text = match &smolweb.notice {
        Notice::None if smolweb.waiting_to_keep.is_some() || smolweb.keeping => {
            "Saving the page…".into()
        },
        Notice::None => return None,
        Notice::Prompt { address, prompt } => format!("{address} asks: {prompt}"),
        Notice::Message(message) => message.clone(),
    };
    Some(Box::new(
        el("p", text)
            .attr("class", "smolweb-status")
            .attr("role", "status"),
    ))
}

pub(in crate::web_tree) fn route_section(page: &TreePage, member: Uuid) -> Child {
    let route = page
        .product
        .as_ref()
        .and_then(|product| read_route(product.source_graph().ok()?, member));
    let Some(route) = route else {
        return Box::new(el("div", ()));
    };
    let lines: Vec<_> = route
        .lines()
        .into_iter()
        .map(|line| el("li", line))
        .collect();
    Box::new(
        el(
            "div",
            (
                el("h3", "How this page was read"),
                el("ul", lines).attr("aria-label", "How this page was read"),
            ),
        )
        .attr("class", "smolweb-route"),
    )
}
