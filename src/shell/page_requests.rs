use std::sync::{Arc, Mutex, PoisonError};

use fetch::ListFilter;
use inker::{PageRequest, RequestDecision, RequestKind};
use netfetcher::{Asked, Destination, RequestFilter, Verdict};
use url::Url;
use uuid::Uuid;

use super::{Shell, ShellEvent};

#[derive(Clone, Default)]
pub(super) struct StoppedPage(Arc<Mutex<Option<String>>>);

impl StoppedPage {
    fn note(&self, address: &str) {
        let mut noted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *noted = Some(address.to_owned());
    }

    fn take(&self) -> Option<String> {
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
        request_filter(self.app.filter.clone(), stopped.clone(), wake)
    }

    pub(super) fn refuse_stopped_pages(&mut self) {
        let hosted = self.content_sessions.hosted.iter();
        let stopped = hosted.filter_map(|(node, state)| Some((*node, state.stopped.take()?)));
        for (node, address) in stopped.collect::<Vec<_>>() {
            self.stop_listed_page(node, &address);
        }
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
    stopped: StoppedPage,
    wake: impl Fn() + Send + Sync + 'static,
) -> inker::RequestFilter {
    inker::RequestFilter::new(move |request| {
        let decision = judge(&lists, request);
        if request.kind == RequestKind::Page && decision == RequestDecision::Block {
            stopped.note(&request.url);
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
