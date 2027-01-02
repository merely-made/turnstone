use std::collections::BTreeMap;

use ::filter_lists::{ListText, Purpose, Rules};
use fetch::FetchUpdate;
use inker::routing::{ENGINE_GENET_LIVERY, ENGINE_SCRYING_WEB, ENGINE_WELD_CHROMIUM};
use netfetcher::{Asked, RequestFilter, Verdict};
use pandect::ApplicationSettings;

use super::*;
use crate::app::sites::Command;
use crate::browse::{PendingFetches, update_from_fetch};
use crate::content::{CapabilityStatus, ContentFacts, ContentLane, DocumentCapabilityFacts};
use crate::settings_pane::ChromeSettings;

const PAGE: &str = "https://example.test/a";
const SITE: &str = "https://example.test";
const BAD: &str = "https://bad.test/page";
const WORSE: &str = "https://worse.test/page";

fn filtered() -> App {
    let mut app = App::test_stub();
    app.apply_chrome_settings_snapshot(&ChromeSettings::from(&ApplicationSettings::default()));
    let filter = Arc::new(ListFilter::default());
    filter.replace_rules(rules());
    app.follow_filter(filter);
    app
}

fn rules() -> Rules {
    let list = |name: &str, text: &str, purpose| ListText {
        name: name.to_owned(),
        text: text.to_owned(),
        purpose,
    };
    let (rules, _) = Rules::compile(&[
        list(
            "Made up dangers",
            "||bad.test^\n||worse.test^",
            Purpose::Badware,
        ),
        list("Made up ads", "||ads.test^", Purpose::Content),
    ]);
    rules
}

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

fn live_and_asking(app: &mut App, page: Uuid) {
    live(app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    let mut facts = app.content.facts(page).unwrap().clone();
    facts.capabilities = DocumentCapabilityFacts {
        request_filter: CapabilityStatus::Partial {
            detail: "web sockets are not asked about".into(),
        },
        ..Default::default()
    };
    app.content.note_live(page, Some(facts));
}

fn reload(node: Uuid) -> Effect {
    let control = ContentControl::Reload;
    Effect::ControlContent { node, control }
}

fn passes(app: &App, url: &str) -> bool {
    let (url, page) = (Url::parse(url).unwrap(), Url::parse(PAGE).unwrap());
    let asked = Asked {
        url: &url,
        method: "GET",
        destination: Destination::Image,
        origin: None,
        visited_page: Some(&page),
    };
    app.filter.judge(&asked) == Verdict::Pass
}

fn fact(app: &App, page: Uuid) -> String {
    let rows: BTreeMap<_, _> = app.connection_report(page, PAGE).into_iter().collect();
    rows[FACT].clone()
}

fn answer_refused(app: &mut App, page: Uuid, request: fetch::FetchRequestId) -> Vec<Effect> {
    let mut pending = PendingFetches::default();
    pending.note_page(request, BAD, page, BAD, false);
    let answer = fetch::RefusedPage {
        request,
        url: BAD.into(),
        refused: BAD.into(),
    };
    let update = update_from_fetch(FetchUpdate::RefusedPage(answer), &mut pending);
    app.apply_update(update.unwrap())
}

fn spawns(effects: &[Effect], node: Uuid, address: &str) -> bool {
    let url = address.to_owned();
    effects.contains(&Effect::SpawnContent { node, url })
}

fn has_tiles(app: &App) -> bool {
    app.reader_pane_for(app.default_graph_pane()).is_some()
}

fn refused(app: &App, page: Uuid) -> Refusal {
    match app.content.get(page) {
        Some(NodeContent::Refused(refusal)) => refusal.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_page_on_a_list_of_dangerous_sites_shows_why_and_opens_only_when_asked() {
    let mut app = filtered();
    let page = open(&mut app, BAD);
    let request = app.content.active_fetch(page).unwrap();
    assert!(!has_tiles(&app));
    let effects = answer_refused(&mut app, page, request);
    assert!(effects.contains(&Effect::CloseContent { node: page }));
    assert!(!spawns(&effects, page, BAD));
    assert!(has_tiles(&app), "the map alone can't show the warning");
    let refusal = refused(&app, page);
    assert_eq!(refusal.address, BAD);
    assert_eq!(refusal.list.as_deref(), Some("Made up dangers"));
    assert_eq!(refusal.rule, "||bad.test^");
    assert!(!refusal.link_followed);
    assert_eq!(fact(&app, page), "Stopped this page");
    let again = answer_refused(&mut app, page, request);
    assert!(again.is_empty(), "the answer was taken");

    let effects = app.update(Action::OpenRefused(page));
    assert!(spawns(&effects, page, BAD));
    assert_eq!(app.content.get(page), Some(&NodeContent::Requested));
    assert!(app.refuse_listed(page, BAD).is_empty());
    assert!(app.update(Action::OpenRefused(page)).is_empty());
    assert!(app.update(Action::LeaveNotShown(page)).is_empty());
}

#[test]
fn a_page_that_is_not_being_looked_at_opens_no_tile_for_its_warning() {
    let mut app = filtered();
    let page = open(&mut app, BAD);
    let request = app.content.active_fetch(page).unwrap();
    open(&mut app, PAGE);
    answer_refused(&mut app, page, request);
    assert_eq!(refused(&app, page).address, BAD);
    assert!(!has_tiles(&app));
}

#[test]
fn going_back_from_a_page_that_did_not_open_shows_the_one_before() {
    for failed in [false, true] {
        let mut app = filtered();
        let page = open(&mut app, PAGE);
        live(&mut app, page, ENGINE_GENET_LIVERY, ContentLane::Document);
        app.update(Action::OpenInWorkbench);
        app.open_address_in_tile(page, BAD.into());
        assert_eq!(app.content_address(page), Some(BAD));
        let effects = if failed {
            app.content.note_failed(page, "no answer".into());
            app.nav_back()
        } else {
            let request = app.content.active_fetch(page).unwrap();
            answer_refused(&mut app, page, request);
            let ways = app.not_shown(page).unwrap().ways;
            assert_eq!(ways[0], ("Go back", Action::LeaveNotShown(page)));
            app.update(Action::LeaveNotShown(page))
        };
        assert!(spawns(&effects, page, PAGE), "{effects:?}");
        assert_eq!(app.content_address(page), Some(PAGE));
        assert_eq!(app.content.get(page), Some(&NodeContent::Requested));
    }
}

#[test]
fn a_link_to_a_dangerous_page_leaves_the_page_it_was_on_to_go_back_to() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    let hosted = |app: &mut App| {
        live(app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
        assert!(!app.refuse_followed(page, BAD).is_empty());
        assert!(refused(app, page).link_followed);
    };
    hosted(&mut app);
    let effects = app.update(Action::LeaveNotShown(page));
    assert!(spawns(&effects, page, PAGE), "{effects:?}");
    hosted(&mut app);
    let effects = app.update(Action::OpenRefused(page));
    assert!(spawns(&effects, page, BAD), "{effects:?}");
    assert_eq!(app.content_address(page), Some(BAD));
    assert!(app.member_can_back(page));
}

#[test]
fn a_page_that_leads_straight_to_a_dangerous_one_is_not_opened_again_by_going_back() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    let detour = "https://example.test/detour";
    app.open_address_in_tile(page, detour.into());
    live(&mut app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    assert!(!app.refuse_listed(page, BAD).is_empty());
    assert!(!refused(&app, page).link_followed);
    let effects = app.update(Action::LeaveNotShown(page));
    assert!(spawns(&effects, page, PAGE), "{effects:?}");
    app.nav_forward();
    live(&mut app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    app.refuse_listed(page, BAD);
    let effects = app.update(Action::OpenRefused(page));
    assert!(spawns(&effects, page, detour), "{effects:?}");
}

#[test]
fn a_second_view_goes_back_along_its_own_history() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    app.update(Action::ReadGraphMember(page));
    live(&mut app, page, ENGINE_SCRYING_WEB, ContentLane::Surface);
    app.update(Action::DuplicateView);
    let view = app.focused_read_target().unwrap().id();
    assert_ne!(view, page);
    live(&mut app, view, ENGINE_SCRYING_WEB, ContentLane::Surface);
    app.refuse_followed(view, BAD);
    assert!(refused(&app, view).link_followed);
    app.update(Action::OpenRefused(view));
    assert_eq!(app.content.get(view), None, "the view is opened anew");
    assert_eq!(app.content_address(view), Some(BAD));
    live(&mut app, view, ENGINE_SCRYING_WEB, ContentLane::Surface);
    app.update(Action::ContentNavigationCommitted {
        member: view,
        url: WORSE.into(),
    });
    app.refuse_listed_pages();
    assert!(!refused(&app, view).link_followed);
    assert_eq!(app.content.get(page), Some(&NodeContent::Live));
    app.update(Action::LeaveNotShown(view));
    assert_eq!(app.content.get(view), None);
    assert_eq!(app.content_address(view), Some(BAD));
    assert_eq!(app.content_address(page), Some(PAGE));
}

#[test]
fn a_refused_feed_reads_as_a_failure() {
    let mut pending = PendingFetches::default();
    let node = Uuid::new_v4();
    pending.note_feed(7, BAD, node, false);
    let answer = fetch::RefusedPage {
        request: 7,
        url: BAD.into(),
        refused: BAD.into(),
    };
    let update = update_from_fetch(FetchUpdate::RefusedPage(answer), &mut pending);
    let Some(Update::FeedFetched { result, .. }) = update else {
        panic!("a refused feed must answer the feed");
    };
    assert_eq!(result.unwrap_err(), format!("{BAD} is on a filter list"));
}

#[test]
fn a_site_without_the_lists_loads_its_open_pages_again() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    live(&mut app, page, ENGINE_GENET_LIVERY, ContentLane::Document);
    let elsewhere = open(&mut app, "https://other.test/");
    live(
        &mut app,
        elsewhere,
        ENGINE_GENET_LIVERY,
        ContentLane::Document,
    );
    assert!(!passes(&app, "https://ads.test/picture.png"));
    assert_eq!(app.site_filtering(page, PAGE), Some(true));
    let effects = app.update(site_lists(false));
    assert!(spawns(&effects, page, PAGE));
    assert!(!effects.contains(&Effect::CloseContent { node: elsewhere }));
    assert!(passes(&app, "https://ads.test/picture.png"));
    assert!(!passes(&app, "https://bad.test/picture.png"));
    assert!(fact(&app, page).starts_with("Off for this site"));
    app.update(site_lists(true));
    assert!(!passes(&app, "https://ads.test/picture.png"));
    assert!(app.browser.sites.is_empty());
}

fn site_lists(on: bool) -> Action {
    let origin = SITE.to_owned();
    Action::Site(Command::Filtering { origin, on })
}

#[test]
fn a_web_view_that_asks_about_its_requests_loads_its_page_again() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    live_and_asking(&mut app, page);
    assert_eq!(app.site_filtering(page, PAGE), Some(true));
    let effects = app.update(site_lists(false));
    assert!(effects.contains(&reload(page)), "{effects:?}");
    assert!(!spawns(&effects, page, PAGE));
    assert!(fact(&app, page).starts_with("Off for this site"));
    live(&mut app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    let effects = app.update(site_lists(true));
    assert!(!effects.contains(&reload(page)), "{effects:?}");
    assert!(!spawns(&effects, page, PAGE));
}

#[test]
fn a_second_view_in_a_web_view_loads_again_by_itself() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    app.update(Action::ReadGraphMember(page));
    live_and_asking(&mut app, page);
    app.update(Action::DuplicateView);
    let view = app.focused_read_target().unwrap().id();
    live_and_asking(&mut app, view);
    let effects = app.update(site_lists(false));
    for session in [page, view] {
        assert!(effects.contains(&reload(session)), "{effects:?}");
    }
    app.content.note_closed(view);
    app.content.note_requested(view);
    let effects = app.update(site_lists(true));
    assert!(effects.contains(&reload(page)), "{effects:?}");
    assert!(!spawns(&effects, view, PAGE), "{effects:?}");
}

#[test]
fn a_blocked_policy_report_is_identified_as_a_report() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    live(&mut app, page, ENGINE_GENET_LIVERY, ContentLane::Document);
    let url = Url::parse("https://ads.test/collector").unwrap();
    let visited = Url::parse(PAGE).unwrap();
    let asked = Asked {
        url: &url,
        method: "POST",
        destination: Destination::Report,
        origin: None,
        visited_page: Some(&visited),
    };
    assert!(app.filter.judge(&asked) != Verdict::Pass);
    assert_eq!(
        app.blocked_requests(page, PAGE),
        [(
            "Report".to_owned(),
            "https://ads.test/collector, by Made up ads: ||ads.test^".to_owned()
        )]
    );
}

#[test]
fn the_reports_say_what_was_blocked_on_a_page() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    live(&mut app, page, ENGINE_GENET_LIVERY, ContentLane::Document);
    assert_eq!(fact(&app, page), "On, nothing blocked");
    assert!(app.blocked_requests(page, PAGE).is_empty());
    assert!(!passes(&app, "https://ads.test/picture.png"));
    assert!(!passes(&app, "https://ads.test/picture.png"));
    assert!(passes(&app, "https://example.test/own.png"));
    assert_eq!(fact(&app, page), "2 of 3 requests blocked");
    assert_eq!(
        app.blocked_requests(page, PAGE),
        [(
            "Image".to_owned(),
            "https://ads.test/picture.png (2 times), by Made up ads: ||ads.test^".to_owned()
        )]
    );
    let sections = crate::inspector_view::inspector_sections(&app);
    assert!(
        sections
            .iter()
            .any(|section| section.title == "Blocked requests")
    );
    live_and_asking(&mut app, page);
    assert_eq!(fact(&app, page), "2 of 3 requests blocked");
    live(&mut app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    assert_eq!(app.site_filtering(page, PAGE), None);
    assert!(fact(&app, page).starts_with("Not used by this viewer"));
}

#[test]
fn open_pages_are_stopped_when_a_list_names_them_or_a_link_leads_there() {
    let mut app = filtered();
    let page = open(&mut app, PAGE);
    let other = open(&mut app, BAD);
    for page in [page, other] {
        live(&mut app, page, ENGINE_WELD_CHROMIUM, ContentLane::Surface);
    }
    let effects = app.refuse_listed_pages();
    assert!(effects.contains(&Effect::CloseContent { node: other }));
    assert_eq!(app.content.get(page), Some(&NodeContent::Live));
    assert!(!refused(&app, other).link_followed);
    assert!(app.refuse_listed_pages().is_empty());
    let next = "https://bad.test/next";
    assert!(!app.refuse_followed(page, next).is_empty());
    assert!(refused(&app, page).link_followed);
}

#[test]
fn an_opened_session_brings_the_sites_it_leaves_out() {
    let mut app = filtered();
    app.browser.edit_site(SITE, |site| site.unfiltered = true);
    assert!(!passes(&app, "https://ads.test/picture.png"));
    app.spare_sites();
    assert!(passes(&app, "https://ads.test/picture.png"));
    let mut store = pandect::NodeFacetStore::new();
    crate::session::web_facets::write_web_states(&mut store, &app.browser);
    let read = crate::session::web_facets::read_web_states(&store);
    assert!(read.sites[SITE].unfiltered);
}
