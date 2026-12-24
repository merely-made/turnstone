use std::collections::VecDeque;

use super::*;
use cambium::{button, el};
use graphshell::signed_clip::{
    ClipLink, ClipRead, ClipSource, clip_origin, keep_clip, max_file_bytes, noun, read_clip, sources,
};
use graphshell::smolweb::{
    GatewayRead, ReadPlan, Reply, SearchService, Services, Skipped, Step, THIS_DEVICE, answered_address,
    keep_read, read_route, readable,
};
use page_load::wire::Outcome;
use page_load::{FetchRequestId, PageLoad, next_fetch_request_id};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

mod asking;
mod signing;
use asking::{
    fetch, fetch_clip, has_device, held_through_device, keep_through_device, read_through_device,
    read_through_friend, sign_through_device, unlock_through_device,
};

const SERVICES_KEY: &str = "graphshell.smolweb.services.v1";
const BUNDLED: &str = include_str!("../../../web/extension/smolweb-services.toml");
const GATEWAY_WAIT_MS: i32 = 30_000;
const CLIP_WAIT_MS: i32 = 10_000;
const FOLDER_WAIT_MS: i32 = 60_000;

enum Arrival {
    Page(Reply),
    Clip(Result<ClipRead, String>),
}

enum Arrived {
    Page(Box<GatewayRead>, Option<Uuid>),
    Clip(Box<ClipRead>),
}

type Inbox = Rc<RefCell<VecDeque<(FetchRequestId, Arrival)>>>;

struct Asking {
    request: FetchRequestId,
    plan: Option<ReadPlan>,
    address: String,
    doing: String,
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
    waiting_to_keep: Option<Arrived>,
    keeping: bool,
    opened: Option<Uuid>,
    notice: Notice,
    last_gateway: Option<String>,
    signing: signing::Signing,
}

impl Smolweb {
    pub(super) fn ready(&self) -> bool {
        !self.inbox.borrow().is_empty()
            || self.waiting_to_keep.is_some()
            || self.opened.is_some()
            || self.signing.answered()
    }

    fn quiet(&mut self) {
        self.load.stop_active();
        self.asking = None;
        self.waiting_to_keep = None;
        self.notice = Notice::None;
        self.signing
            .failed("something else was asked for before this was done");
    }
}

pub(in crate::web_tree) fn services() -> Result<Services, String> {
    let own = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(SERVICES_KEY).ok().flatten());
    match own {
        Some(text) => Services::parse(&text)
            .map_err(|error| format!("Your list of gateways could not be read: {error}")),
        None => Services::parse(BUNDLED),
    }
}

pub(in crate::web_tree) fn searches() -> Vec<SearchService> {
    services()
        .map(|services| services.searches)
        .unwrap_or_default()
}

#[wasm_bindgen]
pub fn check_smolweb_services(text: &str) -> Option<String> {
    Services::parse(text).err()
}

fn gave_no_answer(skipped: &[Skipped]) -> String {
    if skipped.is_empty() {
        return "This browser cannot read Gemini, Gopher or Micron pages by itself. Under “Gemini, Gopher, Micron and \
                signed clips” in the settings, choose “Read through this computer” if it runs Mere's \
                service, Djinn, use a friend's computer, or add a gateway's \
                address."
            .into();
    }
    let reasons: Vec<_> = skipped
        .iter()
        .map(|skipped| format!("{}: {}", skipped.gateway, skipped.problem))
        .collect();
    format!("No gateway could read this page. {}", reasons.join(". "))
}

impl SavedProduct {
    pub(in crate::web_tree) fn can_read_smolweb(&self) -> bool {
        !self.following()
    }

    pub(in crate::web_tree) fn read_smolweb(&mut self, address: &str, from: Option<Uuid>) {
        self.smolweb.quiet();
        if self.following() {
            self.smolweb.notice =
                Notice::Message("This opens in the view that edits this workspace.".into());
            return;
        }
        if let Some(link) = ClipLink::parse(address) {
            self.read_clip(link);
            return;
        }
        let plan = services().and_then(|services| {
            ReadPlan::new(address, &services, self.smolweb.last_gateway.as_deref())
        });
        match plan {
            Ok(mut plan) => {
                let step = plan.start();
                self.take_smolweb_step(step, plan, address.to_owned(), from);
            },
            Err(error) => self.smolweb.notice = Notice::Message(error),
        }
    }

    fn read_clip(&mut self, link: ClipLink) {
        let started = services()
            .and_then(|services| sources(&link, &services.clip_hosts))
            .map(|mut sources| {
                if has_device() && noun(&link) == "clip" {
                    sources.push(ClipSource::own_computers());
                }
                sources
            })
            .and_then(|sources| {
                let abort = web_sys::AbortController::new()
                    .map_err(|_| "This browser cannot stop a read")?;
                Ok((sources, abort))
            });
        let (sources, abort) = match started {
            Ok(started) => started,
            Err(error) => {
                self.smolweb.notice = Notice::Message(error);
                return;
            },
        };
        let request = next_fetch_request_id();
        self.smolweb.load.begin(request);
        let host = (sources.first()).map_or("no host", |from| from.name.as_str());
        self.smolweb.asking = Some(Asking {
            request,
            plan: None,
            address: link.address.to_string(),
            doing: format!("Reading a signed {} through {host}…", noun(&link)),
            from: None,
            abort: abort.clone(),
            timer: None,
        });
        let inbox = self.smolweb.inbox.clone();
        self.spawn_storage_task(async move {
            let signal = abort.signal();
            let limit = max_file_bytes(&link);
            let wait_ms = match noun(&link) {
                "folder" => FOLDER_WAIT_MS,
                _ => CLIP_WAIT_MS,
            };
            let address = link.address.to_string();
            let fetch = |url: String| {
                let (signal, address) = (signal.clone(), address.clone());
                async move {
                    if url == THIS_DEVICE {
                        held_through_device(&address, limit, &signal).await
                    } else {
                        fetch_clip(url, limit, wait_ms, signal).await
                    }
                }
            };
            let unlock = |lock| unlock_through_device(lock, signal.clone());
            let read = read_clip(&link, sources, fetch, unlock).await;
            inbox.borrow_mut().push_back((request, Arrival::Clip(read)));
        });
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
        self.smolweb.signing.failed("you stopped it");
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
                let friend = gateway.friend().map(str::to_owned);
                let route = if gateway.is_this_device() || friend.is_some() {
                    Ok(None)
                } else {
                    gateway.read_url().map(Some)
                };
                let started = route.and_then(|url| {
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
                    let reply = match (url, friend) {
                        (Some(url), _) => fetch(&url, Some(&body), limit, &signal).await,
                        (None, Some(friend)) => {
                            read_through_friend(&friend, &body, limit, &signal).await
                        },
                        (None, None) => read_through_device(&body, limit, &signal).await,
                    };
                    let reply = reply.unwrap_or_else(Reply::Unreachable);
                    inbox
                        .borrow_mut()
                        .push_back((request, Arrival::Page(reply)));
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
                    doing: format!("Reading {address} through {}…", gateway.name),
                    address,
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
                    self.smolweb.waiting_to_keep = Some(Arrived::Page(read, from));
                    Notice::None
                },
                Err(error) => Notice::Message(error),
            },
            Outcome::InputRequired {
                sensitive: true, ..
            } if read.gateway.is_this_device() => Notice::Message(
                "The site asks for a private answer. Answers become part of the page's saved address here, so it was not asked for."
                    .into(),
            ),
            Outcome::InputRequired {
                sensitive: true, ..
            } => Notice::Message(format!(
                "The site asks for a private answer. {gateway} would see it, so it was not asked for here."
            )),
            Outcome::InputRequired { prompt, .. } => Notice::Prompt {
                address: read.answer.head.final_url.clone(),
                prompt: prompt.clone(),
            },
            Outcome::CertificateRequired { status, .. } if read.gateway.is_this_device() => {
                Notice::Message(format!(
                    "The site asks for a personal certificate{}. This extension has none to send.",
                    site(status)
                ))
            },
            Outcome::CertificateRequired { status, .. } => Notice::Message(format!(
                "The site asks for a personal certificate{}. That is not sent through a shared gateway.",
                site(status)
            )),
            Outcome::CertificateChanged { target, .. } => Notice::Message(format!(
                "{gateway} saw a different certificate for {target} than before, so it did not read the page."
            )),
            Outcome::OriginFailed { message, status } => Notice::Message(format!(
                "The site could not answer{}: {message}",
                site(status)
            )),
            Outcome::GatewayRefused { message, .. } => {
                Notice::Message(format!("{gateway} would not read this: {message}"))
            },
            Outcome::GatewayFailed { message } => {
                Notice::Message(format!("{gateway} failed: {message}"))
            },
        };
    }

    pub(super) fn poll_smolweb(&mut self) -> bool {
        let mut changed = self.smolweb.signing.hear();
        loop {
            let Some((request, arrival)) = self.smolweb.inbox.borrow_mut().pop_front() else {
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
            let reply = match arrival {
                Arrival::Page(reply) => reply,
                Arrival::Clip(read) => {
                    match read {
                        Ok(read) => {
                            self.smolweb.waiting_to_keep = Some(Arrived::Clip(Box::new(read)));
                        },
                        Err(problem) => {
                            if !self.smolweb.signing.failed(&problem) {
                                self.smolweb.notice = Notice::Message(problem);
                            }
                        },
                    }
                    changed = true;
                    continue;
                },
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
        let (Some(arrived), Some(mut app)) = (self.smolweb.waiting_to_keep.take(), self.app.take())
        else {
            return false;
        };
        self.saving = true;
        self.smolweb.keeping = true;
        self.smolweb.signing.keep();
        self.save_state = "saving";
        self.status = "Saving the page…".into();
        let (completed, clip_member) = (self.completed.clone(), self.clip_member.clone());
        self.spawn_storage_task(async move {
            let result = async {
                let store = app.host.store();
                let persona = app.host.selected_persona().persona.clone();
                let now = js_sys::Date::now() as u64;
                let kept = match &arrived {
                    Arrived::Page(read, from) => {
                        keep_read(&mut app.host, &store, read, *from, &persona, now).await
                    },
                    Arrived::Clip(read) => {
                        keep_clip(&mut app.host, &store, read, &persona, now).await
                    },
                };
                let member = kept.map_err(|error| error.to_string())?;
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
        self.smolweb.signing.kept(result.err());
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
                    el("p", asking.doing.clone()).attr("role", "status"),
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
    let mut clip = None;
    let mut keepable = None;
    let found = page.product.as_ref().and_then(|product| {
        let graph = product.source_graph().ok()?;
        read_route(graph, member)
            .map(|route| ("How this page was read", route.lines()))
            .or_else(|| {
                let origin = clip_origin(graph, member)?;
                clip = Some(graph.get_node_by_id(member)?.1.url().to_owned());
                let whole = !origin.folder && !origin.restricted;
                keepable = clip.clone().filter(|_| whole && has_device());
                let heading = if origin.folder {
                    "Signed folder"
                } else {
                    "Signed clip"
                };
                Some((heading, origin.lines()))
            })
    });
    let Some((heading, lines)) = found else {
        return Box::new(el("div", ()));
    };
    let lines: Vec<_> = lines.into_iter().map(|line| el("li", line)).collect();
    let said = clip.as_ref().and_then(|address| {
        page.product
            .as_ref()?
            .smolweb
            .signing
            .said_of(address)
            .map(|words| el("p", words).attr("role", "status"))
    });
    Box::new(
        el(
            "div",
            (
                el("h3", heading),
                el("ul", lines).attr("aria-label", heading),
                clip.map(|address| {
                    button("Save its file", move |page: &mut TreePage, _| {
                        if let Some(product) = &mut page.product {
                            product.save_clip_file(address.clone());
                        }
                    })
                }),
                keepable.map(|address| {
                    button("Keep on my other computers", move |page: &mut TreePage, _| {
                        if let Some(product) = &mut page.product {
                            product.keep_elsewhere(address.clone());
                        }
                        page.shared.dirty.set(true);
                    })
                }),
                said,
            ),
        )
        .attr("class", "smolweb-route"),
    )
}
