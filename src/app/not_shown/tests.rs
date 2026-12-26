use fetch::network_choice::network_choice;
use fetch::{CertificateFault, FetchUpdate, ProxyFault};
use inker::routing::{ENGINE_GENET_LIVERY, ENGINE_SCRYING_WEB};
use pandect::NetworkSettings;

use super::*;
use crate::browse::{PendingFetches, update_from_fetch};
use crate::content::{ContentFacts, ContentLane, PageFetchPhase};

const PAGE: &str = "https://tree.example/a";
const OTHER: &str = "https://tree.example/b";

fn open(app: &mut App, address: &str) -> Uuid {
    app.update(Action::OpenAddress(address.into()));
    app.graph_runtimes.focused_member().unwrap()
}

fn live(app: &mut App, page: Uuid, engine: &str, lane: ContentLane) {
    let facts = ContentFacts {
        engine: engine.into(),
        lane,
        structure: None,
        lineage: None,
        capabilities: Default::default(),
    };
    app.content.note_live(page, Some(facts));
}

fn go(app: &App, offline: bool) {
    let chosen = NetworkSettings {
        offline,
        ..Default::default()
    };
    app.network.choose(network_choice(&chosen));
}

fn answer(app: &mut App, page: Uuid, address: &str, why: WireError) -> Vec<Effect> {
    let request = app.content.active_fetch(page).unwrap();
    let mut pending = PendingFetches::default();
    pending.note_page(request, address, page, address, false);
    let answer = fetch::UnreachedPage {
        request,
        url: address.into(),
        why,
    };
    let update = update_from_fetch(FetchUpdate::UnreachedPage(answer), &mut pending);
    app.apply_update(update.unwrap())
}

fn unreached(address: &str, why: WireError) -> Unreached {
    Unreached {
        address: address.into(),
        why,
    }
}

fn spawns(effects: &[Effect], node: Uuid, address: &str) -> bool {
    let url = address.to_owned();
    effects.contains(&Effect::SpawnContent { node, url })
}

fn ways(app: &App, page: Uuid) -> Vec<&'static str> {
    let page = app.not_shown(page).unwrap();
    page.ways.into_iter().map(|(way, _)| way).collect()
}

fn has_tiles(app: &App) -> bool {
    app.reader_pane_for(app.default_graph_pane()).is_some()
}

#[test]
fn a_page_that_was_not_reached_says_why_and_can_be_tried_again() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    let effects = answer(&mut app, page, PAGE, WireError::Refused);
    assert!(effects.contains(&Effect::CloseContent { node: page }));
    assert!(has_tiles(&app), "the map alone shows no reason");
    let shown = app.not_shown(page).unwrap();
    let reason = "Reason: the server refuses the connection".to_owned();
    assert_eq!(shown.facts, [format!("Address: {PAGE}"), reason]);
    assert_eq!(shown.ways[0], ("Try again", Action::TryAgain(page)));
    assert!(!shown.dangerous);
    let effects = app.update(Action::TryAgain(page));
    assert!(spawns(&effects, page, PAGE), "{effects:?}");
    assert_eq!(app.not_shown(page), None);
    assert!(app.update(Action::TryAgain(page)).is_empty());
}

#[test]
fn a_page_that_failed_for_another_reason_opens_a_tile_too() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    let request = app.content.active_fetch(page).unwrap();
    app.apply_update(Update::PageFetched {
        request,
        node: page,
        url: PAGE.into(),
        result: Err("the answer is too long".into()),
    });
    assert!(has_tiles(&app));
    let facts = app.not_shown(page).unwrap().facts;
    assert_eq!(facts, ["Reason: the answer is too long"]);
}

#[test]
fn going_online_loads_the_pages_that_waited_for_it() {
    let mut app = App::test_stub();
    let waiting = open(&mut app, PAGE);
    let broken = open(&mut app, OTHER);
    app.content
        .note_unreached(waiting, unreached(PAGE, WireError::Offline));
    app.content
        .note_unreached(broken, unreached(OTHER, WireError::Refused));
    go(&app, true);
    assert_eq!(app.network_changed(), [Effect::Redraw]);
    if !crate::offline::enabled() {
        let online = Action::Network(Command::Offline(false));
        let shown = app.not_shown(waiting).unwrap();
        assert_eq!(shown.heading, OFFLINE);
        assert_eq!(shown.ways[0], ("Go online", online));
        assert_eq!(shown.note, None);
    }
    go(&app, false);
    assert_eq!(ways(&app, waiting)[0], "Try again");
    let effects = app.network_changed();
    assert!(spawns(&effects, waiting, PAGE), "{effects:?}");
    assert!(!spawns(&effects, broken, OTHER), "{effects:?}");
}

#[test]
fn the_ways_on_and_the_warning_follow_the_reason() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    let silent = WireError::Proxy("proxy.example:3128".into(), ProxyFault::Silent);
    let expired = WireError::Untrusted(CertificateFault::Expired);
    for (why, settings, dangerous) in [
        (silent, true, false),
        (WireError::ProxyScript("it is empty".into()), true, false),
        (WireError::NamesSilent("names.example".into()), true, false),
        (expired, false, true),
        (WireError::NoAddress("tree.example".into()), false, false),
    ] {
        app.content.note_unreached(page, unreached(PAGE, why));
        let shown = app.not_shown(page).unwrap();
        assert_eq!(ways(&app, page).contains(&"Network settings"), settings);
        assert_eq!(shown.dangerous, dangerous, "{shown:?}");
        assert_eq!(shown.note.is_some(), dangerous, "{shown:?}");
    }
}

#[test]
fn a_page_in_a_web_view_is_left_to_it_and_starts_only_online() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    let request = app.content.active_fetch(page).unwrap();
    live(&mut app, page, ENGINE_SCRYING_WEB, ContentLane::Surface);
    let mut pending = PendingFetches::default();
    pending.note_page(request, PAGE, page, PAGE, false);
    let late = fetch::UnreachedPage {
        request,
        url: PAGE.into(),
        why: WireError::Silent,
    };
    let update = update_from_fetch(FetchUpdate::UnreachedPage(late), &mut pending);
    assert!(app.apply_update(update.unwrap()).is_empty());
    assert_eq!(app.content.get(page), Some(&NodeContent::Live));

    assert!(app.stop_web_view(page, OTHER).is_empty());
    go(&app, true);
    assert!(app.stop_web_view(page, "http://127.0.0.1:8080/").is_empty());
    assert!(app.stop_web_view(page, "about:blank").is_empty());
    assert!(!app.stop_web_view(page, OTHER).is_empty());
    let page = app.not_shown(page).unwrap();
    assert_eq!(page.facts, [format!("Address: {OTHER}")]);
}

#[test]
fn a_web_view_that_stays_offline_is_not_loading_and_says_so_until_it_is_online() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    live(&mut app, page, ENGINE_SCRYING_WEB, ContentLane::Surface);
    app.content.note_surface_started(page);
    go(&app, true);
    app.web_view_left_offline(page, PAGE);
    let phase = app.content.fetch_phase(page);
    assert!(matches!(phase, Some(PageFetchPhase::Settled { .. })));
    app.network_changed();
    let notice = app.reading.workbench_notice.clone();
    assert!(notice.is_some_and(|notice| notice.contains(PAGE)));
    go(&app, false);
    app.network_changed();
    assert_eq!(app.reading.workbench_notice, None);
    app.refuse_workbench("another matter".into());
    app.network_changed();
    assert!(app.reading.workbench_notice.is_some());
}

#[test]
fn going_back_from_a_page_that_was_not_reached_shows_the_one_before() {
    let mut app = App::test_stub();
    let page = open(&mut app, PAGE);
    live(&mut app, page, ENGINE_GENET_LIVERY, ContentLane::Document);
    app.update(Action::OpenInWorkbench);
    app.open_address_in_tile(page, OTHER.into());
    answer(&mut app, page, OTHER, WireError::Silent);
    assert_eq!(ways(&app, page), ["Try again", "Go back"]);
    let effects = app.update(Action::LeaveNotShown(page));
    assert!(spawns(&effects, page, PAGE), "{effects:?}");
    assert_eq!(app.content_address(page), Some(PAGE));
}

#[test]
fn a_feed_that_was_not_reached_reads_as_a_failure() {
    let mut pending = PendingFetches::default();
    pending.note_feed(7, PAGE, Uuid::new_v4(), false);
    let answer = fetch::UnreachedPage {
        request: 7,
        url: PAGE.into(),
        why: WireError::Offline,
    };
    let update = update_from_fetch(FetchUpdate::UnreachedPage(answer), &mut pending);
    let Some(Update::FeedFetched { result, .. }) = update else {
        panic!("a feed must be answered");
    };
    assert_eq!(result.unwrap_err(), WireError::Offline.to_string());
}
