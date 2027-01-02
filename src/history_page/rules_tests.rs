use inker::SessionModifiers;
use kernel::geometry::PortablePoint;
use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};
use kernel::graph::{Graph, NodeHistoryTransitionKind as Kind};
use pandect::{HistorySessions, PersonaId};
use uuid::Uuid;
use winit::keyboard::{Key, NamedKey};

use super::input::{PageKey, covers, page_key};
use super::reader::DigestCache;
use super::*;
use crate::action::{Action, Effect};
use crate::app::App;
use crate::app::sites::Command;
use crate::reading_view::place::{past_first_screen, tall_enough};
use crate::reading_view::save_timer::{SETTLE, SaveTimer};
use crate::reading_view::{PageSample, ReadTarget, ReadingProgress, ReadingState};
use crate::shell_services::BrowserCommand;
use crate::surface::SurfaceId;

const ESSAY: &str = "https://essays.test/long";
const NEXT: &str = "https://essays.test/next";
const SIZE: (u32, u32) = (1180, 800);

fn app_at(root: &std::path::Path) -> App {
    App::test_stub_at(root.to_path_buf())
}

fn open_page(app: &mut App, address: &str) -> ReadTarget {
    app.update(Action::OpenAddress(address.into()));
    app.update(Action::OpenInWorkbench);
    app.focused_read_target().expect("a page in a tile")
}

fn follow(app: &mut App, member: Uuid, address: &str) {
    app.update(Action::ContentNavigationCommitted {
        member,
        url: address.into(),
    });
    assert_eq!(app.member_address(member), Some(address));
}

pub(super) fn scroll_to(
    reading: &mut ReadingState,
    (member, address): (Uuid, &str),
    places: &[f32],
    (window_h, content_h): (f32, f32),
    anchor: Option<&tabard::ReadingAnchor>,
) {
    for &scroll_y in places {
        let page = PageSample {
            surface: SurfaceId(1),
            member,
            address,
            title: Some("The long essay"),
            window_h,
            content_h,
            scroll_y,
            restored: false,
            anchor,
            at_ms: 1,
        };
        reading.observe_page(page, 0.90);
    }
}

fn read_half(app: &mut App, target: ReadTarget) {
    let address = app.member_address(target.member).unwrap().to_owned();
    let page = (target.member, address.as_str());
    scroll_to(&mut app.reading, page, &[0.0, 900.0], (600.0, 3_000.0), None);
}

fn show(app: &mut App) {
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut DigestCache::default());
}

fn unfinished(app: &App) -> Vec<&str> {
    let rows = app.history_page.model.unfinished.iter();
    rows.map(|row| row.url.as_str()).collect()
}

fn coming_back(app: &App) -> Vec<&str> {
    let rows = app.history_page.model.keep_coming_back.iter();
    rows.map(|row| row.url.as_str()).collect()
}

fn forget(app: &mut App, site: &str) -> Vec<Effect> {
    app.update(Action::Site(Command::Forget(site.into())))
}

fn visit(graph: &mut Graph, id: u128, url: &str, visits: &[(Kind, u64)]) {
    let id = Uuid::from_u128(id);
    add_node(graph, Some(id), url.to_owned(), PortablePoint::zero());
    for &(transition, timestamp_ms) in visits {
        apply_graph_delta(
            graph,
            GraphDelta::ReplayNavigateNodeById {
                node_id: id,
                url: url.to_owned(),
                transition,
                timestamp_ms,
                last_session_visited: 1,
            },
        );
    }
}

fn without_address_bar(app: &mut App) {
    let mut chrome = app.shell_chrome_config().clone();
    chrome.history_page.address_bar = false;
    app.set_shell_chrome_config(chrome);
}

fn shorter_lists(app: &mut App) {
    let rows = app.effective_history_config().list_rows - 1;
    let mut chrome = app.shell_chrome_config().clone();
    chrome.history_page.list_rows = Some(rows as _);
    app.set_shell_chrome_config(chrome);
}

#[test]
fn settings_that_stay_the_same_ask_for_nothing_and_leave_the_address_bar_open() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    without_address_bar(&mut app);
    show(&mut app);
    app.update(Action::OmnibarOpen { command: false });
    assert!(app.follow_history_settings().is_empty());
    assert!(app.omnibar.open && app.omnibar.new_tile);

    shorter_lists(&mut app);
    assert!(!app.follow_history_settings().is_empty());
    assert!(app.omnibar.open);
}

#[test]
fn switching_the_address_bar_off_closes_the_one_the_page_opened() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    show(&mut app);
    assert!(app.omnibar.open);
    without_address_bar(&mut app);
    app.follow_history_settings();
    assert!(!app.omnibar.open && app.history_page.open);
}

#[test]
fn a_link_followed_in_a_half_read_tile_starts_the_new_page_unread() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    read_half(&mut app, target);
    follow(&mut app, target.member, NEXT);
    show(&mut app);
    assert_eq!(unfinished(&app), [ESSAY]);
    assert_eq!(app.history_page.model.unfinished[0].title, "The long essay");
}

#[test]
fn a_full_reading_file_drops_progress_and_keeps_the_rest() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    app.update(Action::Reading(crate::reading_view::ReadAction::Command(
        target,
        cambium::ReadCommand::Larger,
    )));
    let chosen = app.reading.preferences(target);
    let limit = app.reading.limits.remembered_ids;
    for at in 0..=limit as u128 {
        let place = format!("https://essays.test/{at}");
        let progress = ReadingProgress {
            furthest: 0.5,
            ..Default::default()
        };
        app.reading.progress.insert(place, progress);
    }
    app.reading.save(root.path()).unwrap();
    let kept = ReadingState::load(root.path());
    assert_eq!(kept.load_error, None);
    assert_eq!(kept.preferences(target), chosen);
    assert!(!kept.progress.is_empty() && kept.progress.len() < limit);
}

#[test]
fn a_closed_page_keeps_nothing_to_show_next_time() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    read_half(&mut app, target);
    show(&mut app);
    assert_eq!(unfinished(&app), [ESSAY]);
    app.update(Action::OmnibarClose);
    forget(&mut app, "https://essays.test");
    app.update(Action::NewTile);
    assert!(unfinished(&app).is_empty() && app.history_page.model.last_trail.is_none());
}

#[test]
fn a_refresh_nobody_asked_for_waits_until_the_pointer_leaves() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    read_half(&mut app, target);
    show(&mut app);
    app.history_page.set_pointer_inside(true);
    shorter_lists(&mut app);
    let asked = |effects: &[Effect]| {
        effects.iter().find_map(|effect| match effect {
            Effect::RefreshHistoryPage {
                generation,
                user_initiated,
            } => Some((*generation, *user_initiated)),
            _ => None,
        })
    };
    let (generation, user) = asked(&app.follow_history_settings()).unwrap();
    app.accept_history_page(generation, user, HistoryPageModel::default());
    assert_eq!(unfinished(&app), [ESSAY]);
    app.history_page.set_pointer_inside(false);
    assert!(unfinished(&app).is_empty());

    app.history_page.set_pointer_inside(true);
    app.update(Action::HistoryPage(HistoryPageAction::SetSessions(
        HistorySessions::Current,
    )));
    shorter_lists(&mut app);
    let (_, user) = asked(&app.follow_history_settings()).unwrap();
    assert!(user, "the switch the person pressed still shows at once");
}

#[test]
fn with_the_address_bar_off_the_page_takes_every_key_but_its_own() {
    let mut app = App::test_stub();
    without_address_bar(&mut app);
    app.update(Action::NewTile);
    assert!(app.history_page.open && !app.omnibar.open);
    let none = SessionModifiers::default();
    let character = |text: &str| Key::Character(text.into());
    let delete = Key::Named(NamedKey::Delete);
    for key in [delete, character(" "), character("i"), character("q"), character("e"), character("h")] {
        assert_eq!(page_key(&mut app, &key, none, None, true), PageKey::Take, "{key:?}");
    }
    let control = SessionModifiers {
        control: true,
        ..none
    };
    for chord in [BrowserCommand::CloseTile, BrowserCommand::Reload, BrowserCommand::Back] {
        let taken = page_key(&mut app, &character("w"), control, Some(chord), false);
        assert_eq!(taken, PageKey::Take, "{chord:?}");
    }
    for (chord, action) in [
        (BrowserCommand::NewTile, Action::NewTile),
        (BrowserCommand::Address, Action::OmnibarOpen { command: false }),
        (BrowserCommand::Commands, Action::OmnibarOpen { command: true }),
        (BrowserCommand::NewWindow, Action::NewWindow),
    ] {
        let done = page_key(&mut app, &character("t"), control, Some(chord), false);
        assert_eq!(done, PageKey::Do(action));
    }
    let escape = page_key(&mut app, &Key::Named(NamedKey::Escape), none, None, false);
    assert_eq!(escape, PageKey::Do(Action::OmnibarClose));
}

#[test]
fn with_the_address_bar_on_typing_still_reaches_it() {
    let mut app = App::test_stub();
    app.update(Action::NewTile);
    assert!(app.omnibar.open);
    let none = SessionModifiers::default();
    let letter = Key::Character("i".into());
    app.history_page.focused_control = Some(0);
    assert_eq!(page_key(&mut app, &letter, none, None, true), PageKey::Pass);
    assert_eq!(app.history_page.focused_control, None);
}

#[test]
fn the_page_over_the_workspace_covers_the_map_below_it() {
    let mut app = App::test_stub();
    without_address_bar(&mut app);
    assert!(!covers(&app, SIZE, (600.0, 400.0)));
    app.update(Action::NewTile);
    assert!(covers(&app, SIZE, (600.0, 400.0)));
    assert!(!covers(&app, SIZE, (600.0, 2.0)), "the toolbar stays usable");
}

#[test]
fn a_forgotten_site_is_forgotten_by_one_persona() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    app.now_ms = Some(50_000);
    let mut graph = Graph::new();
    visit(&mut graph, 1, ESSAY, &[(Kind::UrlTyped, 10_000)]);
    app.graph_runtimes.set_graph(graph);
    forget(&mut app, "https://essays.test");
    show(&mut app);
    assert!(app.history_page.model.last_trail.is_none());

    let mut request = app.build_history_digest_request(1, true);
    request.current.persona_id = PersonaId::new();
    let other = super::reader::build_model(&mut DigestCache::default(), &request);
    assert!(other.last_trail.is_some(), "another persona still has its visits");
}

#[test]
fn a_forgotten_site_leaves_no_copy_and_goes_once_nothing_older_is_held() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    app.now_ms = Some(50_000);
    let mut graph = Graph::new();
    visit(&mut graph, 1, ESSAY, &[(Kind::UrlTyped, 10_000)]);
    app.graph_runtimes.set_graph(graph);
    forget(&mut app, "https://essays.test");
    forget(&mut app, "https://gone.test");
    let names = || -> Vec<String> {
        let entries = std::fs::read_dir(root.path()).unwrap().flatten();
        let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
        names.filter(|name| name.starts_with("forgotten-sites")).collect()
    };
    assert_eq!(names(), ["forgotten-sites.json"]);
    show(&mut app);
    let written = std::fs::read_to_string(root.path().join("forgotten-sites.json")).unwrap();
    assert!(written.contains("essays.test") && !written.contains("gone.test"), "{written}");
    app.graph_runtimes.set_graph(Graph::new());
    app.compute_history_page_now(&mut DigestCache::default());
    assert!(names().is_empty());
}

#[test]
fn a_forgotten_sites_file_that_cannot_be_used_is_reported() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let file = root.path().join("forgotten-sites.json");
    std::fs::write(&file, b"{damaged").unwrap();
    forget(&mut app, "https://essays.test");
    let notice = app.reading.workbench_notice.clone().unwrap_or_default();
    assert!(notice.contains("https://essays.test"), "{notice:?}");
    assert_eq!(std::fs::read(&file).unwrap(), b"{damaged");
    show(&mut app);
    let notices = app.history_page.model.notices();
    assert!(notices.iter().any(|notice| notice.contains("forgotten")), "{notices:?}");
}

#[test]
fn only_a_row_opened_from_unfinished_restores_a_place() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    read_half(&mut app, target);
    app.reading.save(root.path()).unwrap();
    let loaded = ReadingState::load(root.path());
    assert!(!loaded.progress.is_empty() && loaded.pending_scroll_restore.is_empty());

    assert!(!tall_enough(900.0, 600.0, 1_000.0));
    assert!(tall_enough(900.0, 600.0, 1_500.0));
}

#[test]
fn an_unfinished_row_opens_its_own_address_when_the_tile_has_moved_on() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    follow(&mut app, target.member, NEXT);
    let row = UnfinishedTarget {
        session: app.session_id,
        member: target.member,
        url: ESSAY.into(),
        anchor: None,
        scroll_y: Some(900.0),
    };
    app.update(Action::HistoryPage(HistoryPageAction::OpenUnfinished(row)));
    let shown = app.focused_read_target().unwrap();
    assert_ne!(shown.member, target.member);
    assert_eq!(app.member_address(shown.member), Some(ESSAY));
    assert_eq!(app.reading.pending_scroll_restore.len(), 1);
}

#[test]
fn opening_a_page_again_at_the_top_keeps_the_place_left_in_it() {
    let mut reading = ReadingState::default();
    let page = (Uuid::from_u128(1), ESSAY);
    let size = (600.0, 3_000.0);
    scroll_to(&mut reading, page, &[0.0, 900.0], size, None);
    let left = reading.progress.clone();
    scroll_to(&mut reading, page, &[0.0], size, None);
    assert_eq!(reading.progress, left);

    reading.restore_place(page.0, "https://essays.test/long#part", 900.0);
    assert_eq!(reading.place_to_restore(page.0, ESSAY, 600.0, 1_000.0), None);
    assert_eq!(reading.place_to_restore(page.0, ESSAY, 600.0, 3_000.0), Some(900.0));
    assert_eq!(reading.place_to_restore(page.0, NEXT, 600.0, 3_000.0), None);
    scroll_to(&mut reading, page, &[40.0], size, None);
    assert!(reading.pending_scroll_restore.is_empty(), "scrolling by hand wins");
}

#[test]
fn past_the_first_screen_is_one_window_or_half_of_what_is_left() {
    assert!(!past_first_screen(1.0, 600.0, 6_000.0));
    assert!(!past_first_screen(599.0, 600.0, 6_000.0));
    assert!(past_first_screen(600.0, 600.0, 6_000.0));
    assert!(!past_first_screen(99.0, 600.0, 800.0));
    assert!(past_first_screen(100.0, 600.0, 800.0));
    assert!(!past_first_screen(0.0, 600.0, 600.0));
}

#[test]
fn keep_coming_back_to_wants_two_visits_and_a_reload_is_none() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    app.now_ms = Some(100_000);
    let mut graph = Graph::new();
    visit(&mut graph, 1, "https://once.test/", &[(Kind::UrlTyped, 10_000)]);
    let reloaded = [(Kind::UrlTyped, 11_000), (Kind::Reload, 12_000), (Kind::Reload, 13_000)];
    visit(&mut graph, 2, "https://reloaded.test/", &reloaded);
    visit(&mut graph, 3, "https://twice.test/", &[(Kind::UrlTyped, 14_000)]);
    visit(&mut graph, 4, "https://twice.test/", &[(Kind::LinkClick, 15_000)]);
    visit(&mut graph, 5, "https://latest.test/", &[(Kind::UrlTyped, 90_000)]);
    app.graph_runtimes.set_graph(graph);
    show(&mut app);
    assert_eq!(coming_back(&app), ["https://twice.test/"]);
}

#[test]
fn reading_state_is_saved_once_scrolling_settles() {
    let start = std::time::Instant::now();
    let mut timer = SaveTimer::default();
    assert!(!timer.due(start) && timer.deadline().is_none());
    timer.changed(start);
    assert!(!timer.due(start));
    let later = start + SETTLE / 2;
    timer.changed(later);
    assert!(!timer.due(start + SETTLE), "still scrolling");
    assert_eq!(timer.deadline(), Some(later + SETTLE));
    assert!(timer.due(later + SETTLE));
    timer.saved();
    assert!(!timer.due(later + SETTLE) && !timer.pending());
}

#[test]
fn visits_noted_on_a_node_count_the_same_in_every_session() {
    use incipit_session::access::{AccessContext, record_access};
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    app.now_ms = Some(50_000);
    let mut graph = Graph::new();
    let noted = add_node(&mut graph, None, "https://noted.test/".into(), PortablePoint::zero());
    for at_ms in [10_000, 20_000, 30_000] {
        let context = AccessContext {
            persona: "p".into(),
            device: "d".into(),
            at_ms,
        };
        record_access(&mut graph, noted, &context, "turnstone").unwrap();
    }
    visit(&mut graph, 2, "https://latest.test/", &[(Kind::UrlTyped, 40_000)]);
    app.graph_runtimes.set_graph(graph);
    show(&mut app);
    assert!(coming_back(&app).is_empty());
}

#[test]
fn a_screen_reader_can_focus_and_open_every_control_once() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    let target = open_page(&mut app, ESSAY);
    read_half(&mut app, target);
    follow(&mut app, target.member, NEXT);
    show(&mut app);
    let config = app.effective_history_config();
    let wanted = app.history_page.model.interactive_actions(&config);
    let (tree, routes) = crate::a11y::project_app_with_routes(&app);
    for (index, action) in wanted.iter().enumerate() {
        let matching: Vec<_> = routes
            .iter()
            .filter(|(_, envelope)| {
                envelope.provenance
                    == crate::a11y::A11yRoute::HistoryControl {
                        index,
                        action: action.clone(),
                    }
            })
            .collect();
        assert_eq!(matching.len(), 1, "{action:?}");
        let (_, node) = tree.nodes.iter().find(|(id, _)| id == matching[0].0).unwrap();
        assert!(node.supports_action(accesskit::Action::Click));
        assert!(node.supports_action(accesskit::Action::Focus));
        app.history_page.focused_control = Some(index);
        assert_eq!(crate::a11y::host_input_focus(&app), Some(*matching[0].0));
    }
}

#[test]
fn the_toolbar_tree_does_not_publish_the_page_a_second_time() {
    let root = tempfile::tempdir().unwrap();
    let mut app = app_at(root.path());
    show(&mut app);
    assert_eq!(app.history_page_read_pane(), None);
    let mut chrome = crate::chrome_view::ChromeSurfaces::new();
    chrome.sync(&app, &[(0, SIZE.0 as f32, SIZE.1 as f32)]);
    chrome.scene(0, SIZE.0, SIZE.1);
    let controls = chrome.accessibility_controls(SIZE.0, SIZE.1);
    assert!(!controls.is_empty());
    let labels: Vec<_> = controls.iter().filter_map(|(_, node, ..)| node.label()).collect();
    assert!(!labels.contains(&"All sessions"), "{labels:?}");
}
