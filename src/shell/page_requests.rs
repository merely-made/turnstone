use std::sync::{Arc, Mutex, PoisonError};

use fetch::{ListFilter, Network, WireError};
use inker::{PageRequest, RequestDecision, RequestKind};
use netfetcher::{Asked, Destination, RequestFilter, Verdict};
use url::Url;
use uuid::Uuid;

use super::{Shell, ShellEvent};
use crate::content::Unreached;
use crate::network::is_out_of_reach;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stop {
    Listed(String),
    Offline(String),
}

#[derive(Clone, Default)]
pub(super) struct StoppedPage(Arc<Mutex<Option<Stop>>>);

impl StoppedPage {
    fn note(&self, stop: Stop) {
        let mut noted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *noted = Some(stop);
    }

    fn take(&self) -> Option<Stop> {
        let mut noted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        noted.take()
    }
}

impl Shell {
    pub(super) fn page_request_filter(&self, stopped: &StoppedPage) -> inker::RequestFilter {
        let proxy = self.proxy.clone();
        let wake = move || {
            let _ = proxy.send_event(ShellEvent::ActorWake);
        };
        let (lists, network) = (self.app.filter.clone(), self.app.network.clone());
        request_filter(lists, network, stopped.clone(), wake)
    }

    pub(super) fn refuse_stopped_pages(&mut self) {
        let hosted = self.content_sessions.hosted.iter();
        let stopped = hosted.filter_map(|(node, state)| Some((*node, state.stopped.take()?)));
        for (node, stop) in stopped.collect::<Vec<_>>() {
            match stop {
                Stop::Listed(address) => {
                    self.stop_listed_page(node, &address);
                },
                Stop::Offline(address) => self.leave_page_offline(node, address),
            }
        }
    }

    fn leave_page_offline(&mut self, node: Uuid, address: String) {
        let hosted = self.content_sessions.hosted.get(&node);
        if hosted.is_some_and(|state| state.shown) {
            self.app.web_view_left_offline(node, &address);
            self.request_redraw();
            return;
        }
        let why = WireError::Offline;
        let effects = self.app.show_unreached(node, Unreached { address, why });
        self.run_effects(effects);
    }

    pub(super) fn stop_listed_page(&mut self, node: Uuid, address: &str) -> bool {
        let hosted = self.content_sessions.hosted.get(&node);
        let refused = match hosted.is_some_and(|state| state.shown) {
            true => self.app.refuse_followed(node, address),
            false => self.app.refuse_listed(node, address),
        };
        let stopped = !refused.is_empty();
        self.run_effects(refused);
        stopped
    }
}

fn request_filter(
    lists: Arc<ListFilter>,
    network: Arc<Network>,
    stopped: StoppedPage,
    wake: impl Fn() + Send + Sync + 'static,
) -> inker::RequestFilter {
    inker::RequestFilter::new(move |request| {
        let (decision, stop): (_, fn(String) -> Stop) =
            match is_out_of_reach(&network, &request.url) {
                true => (RequestDecision::Block, Stop::Offline),
                false => (judge(&lists, request), Stop::Listed),
            };
        if request.kind == RequestKind::Page && decision == RequestDecision::Block {
            stopped.note(stop(request.url.clone()));
            wake();
        }
        decision
    })
}

fn judge(lists: &ListFilter, request: &PageRequest) -> RequestDecision {
    let read = |address: &str| Url::parse(address).ok();
    let Some(url) = read(&request.url) else {
        return RequestDecision::Allow;
    };
    let asker = request.asker.as_deref().and_then(read);
    let origin = asker.as_ref().map(Url::origin);
    let page = request.page.as_deref().and_then(read).or(asker);
    let verdict = lists.judge(&Asked {
        url: &url,
        method: &request.method,
        destination: destination(request.kind),
        origin: origin.as_ref(),
        visited_page: page.as_ref().filter(|_| request.kind != RequestKind::Page),
    });
    match (verdict, request.kind) {
        (Verdict::Block, _) => RequestDecision::Block,
        (Verdict::Rewrite(url), RequestKind::Page | RequestKind::Frame) => {
            RequestDecision::Redirect(url.into())
        },
        (Verdict::Pass | Verdict::Rewrite(_), _) => RequestDecision::Allow,
    }
}

fn destination(kind: RequestKind) -> Destination {
    match kind {
        RequestKind::Page => Destination::Document,
        RequestKind::Frame => Destination::Iframe,
        RequestKind::Script => Destination::Script,
        RequestKind::Style => Destination::Style,
        RequestKind::Image => Destination::Image,
        RequestKind::Font => Destination::Font,
        RequestKind::Media => Destination::Video,
        RequestKind::Data | RequestKind::Socket | RequestKind::Ping => Destination::Empty,
        RequestKind::Other => Destination::Text,
    }
}

#[cfg(test)]
#[path = "page_requests/tests.rs"]
mod tests;
