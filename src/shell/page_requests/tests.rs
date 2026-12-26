use std::sync::atomic::{AtomicU32, Ordering};

use ::filter_lists::{ListText, Purpose, Rules};
use pandect::NetworkSettings;

use super::*;

const PAGE: &str = "https://news.test/today";
const BAD: &str = "https://bad.test/page";

struct Checked {
    lists: Arc<ListFilter>,
    network: Arc<Network>,
    stopped: StoppedPage,
    woken: Arc<AtomicU32>,
    filter: inker::RequestFilter,
}

fn checked() -> Checked {
    let list = |name: &str, text: &str, purpose| ListText {
        name: name.to_owned(),
        text: text.to_owned(),
        purpose,
    };
    let (rules, _) = Rules::compile(&[
        list("Made up dangers", "||bad.test^", Purpose::Badware),
        list(
            "Made up ads",
            "||ads.test^\n$removeparam=tag",
            Purpose::Content,
        ),
    ]);
    let lists = Arc::new(ListFilter::default());
    lists.replace_rules(rules);
    let network = Arc::new(Network::default());
    let stopped = StoppedPage::default();
    let woken = Arc::new(AtomicU32::new(0));
    let wakes = woken.clone();
    let wake = move || {
        wakes.fetch_add(1, Ordering::Relaxed);
    };
    Checked {
        filter: request_filter(lists.clone(), network.clone(), stopped.clone(), wake),
        lists,
        network,
        stopped,
        woken,
    }
}

impl Checked {
    fn ask(
        &self,
        kind: RequestKind,
        url: &str,
        page: Option<&str>,
        asker: Option<&str>,
    ) -> RequestDecision {
        self.filter.judge(&PageRequest {
            url: url.to_owned(),
            method: "GET".to_owned(),
            kind,
            page: page.map(str::to_owned),
            asker: asker.map(str::to_owned),
        })
    }

    fn counts(&self, page: &str) -> (u32, u32) {
        self.lists.counts(&Url::parse(page).unwrap())
    }
}

#[test]
fn what_a_page_loads_is_checked_and_counted_for_it() {
    let checked = checked();
    let ask = |kind, url| checked.ask(kind, url, Some(PAGE), None);
    for (kind, url) in [
        (RequestKind::Image, "https://ads.test/picture.png"),
        (RequestKind::Frame, "https://ads.test/frame"),
        (RequestKind::Data, "https://bad.test/data"),
        (RequestKind::Socket, "wss://ads.test/socket"),
        (RequestKind::Other, "https://ads.test/worker.js"),
    ] {
        assert_eq!(ask(kind, url), RequestDecision::Block, "{url}");
    }
    let own = ask(RequestKind::Image, "https://news.test/picture.png");
    assert_eq!(own, RequestDecision::Allow);
    assert_eq!(checked.counts(PAGE), (6, 5));
    assert_eq!(checked.stopped.take(), None);
    assert_eq!(checked.woken.load(Ordering::Relaxed), 0);
}

#[test]
fn a_request_without_a_page_counts_for_the_one_that_asked() {
    let checked = checked();
    let ask = |url| checked.ask(RequestKind::Data, url, None, Some(PAGE));
    assert_eq!(ask("https://ads.test/data"), RequestDecision::Block);
    assert_eq!(checked.counts(PAGE), (1, 1));
    let site = Url::parse(PAGE).unwrap().origin();
    checked.lists.leave_unfiltered([site]);
    assert_eq!(ask("https://ads.test/data"), RequestDecision::Allow);
    assert_eq!(ask("https://bad.test/data"), RequestDecision::Block);
}

#[test]
fn a_dangerous_page_is_stopped_and_named_to_the_shell() {
    let checked = checked();
    let ask = |url| checked.ask(RequestKind::Page, url, None, Some(PAGE));
    assert_eq!(ask("https://ads.test/"), RequestDecision::Allow);
    assert_eq!(checked.stopped.take(), None);
    assert_eq!(ask(BAD), RequestDecision::Block);
    assert_eq!(checked.woken.load(Ordering::Relaxed), 1);
    assert_eq!(checked.stopped.take(), Some(Stop::Listed(BAD.to_owned())));
    assert_eq!(checked.stopped.take(), None);
    checked.lists.open_anyway(&Url::parse(BAD).unwrap());
    assert_eq!(ask(BAD), RequestDecision::Allow);
}

#[test]
fn nothing_is_loaded_while_offline_mode_is_on() {
    let checked = checked();
    let offline = NetworkSettings {
        offline: true,
        ..Default::default()
    };
    let choice = fetch::network_choice::network_choice(&offline);
    checked.network.choose(choice);
    let ask = |kind, url| checked.ask(kind, url, Some(PAGE), None);
    for (kind, url) in [
        (RequestKind::Image, "https://news.test/picture.png"),
        (RequestKind::Socket, "wss://news.test/socket"),
    ] {
        assert_eq!(ask(kind, url), RequestDecision::Block, "{url}");
    }
    assert_eq!(checked.stopped.take(), None);
    assert_eq!(ask(RequestKind::Page, BAD), RequestDecision::Block);
    assert_eq!(checked.stopped.take(), Some(Stop::Offline(BAD.to_owned())));
    assert_eq!(checked.woken.load(Ordering::Relaxed), 1);
    for near in [
        "http://127.0.0.1:8080/",
        "data:text/plain,near",
        "about:blank",
    ] {
        assert_eq!(
            ask(RequestKind::Page, near),
            RequestDecision::Allow,
            "{near}"
        );
    }
}

#[test]
fn only_pages_and_frames_are_sent_elsewhere() {
    let checked = checked();
    let url = "https://news.test/next?tag=mail&day=2";
    let clean = RequestDecision::Redirect("https://news.test/next?day=2".to_owned());
    for (kind, decision) in [
        (RequestKind::Page, clean.clone()),
        (RequestKind::Frame, clean),
        (RequestKind::Data, RequestDecision::Allow),
    ] {
        assert_eq!(checked.ask(kind, url, Some(PAGE), None), decision);
    }
}
