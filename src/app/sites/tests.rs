use inker::routing::{ENGINE_GENET_LIVERY, ENGINE_WELD_CHROMIUM};

use super::*;
use crate::content::{
    CapabilityStatus, ContentFacts, ContentLane, DocumentCapabilityFacts, EngineAvailability,
    EngineDescriptor, EngineFamily,
};
use crate::session::web_facets::{read_web_states, write_web_states};

const SITE: &str = "https://example.test";
const WELD: &str = "Always open with Weld: https://example.test";

fn app() -> (App, Uuid) {
    let mut app = App::test_stub();
    app.engine_inventory = vec![EngineDescriptor {
        id: ENGINE_WELD_CHROMIUM.into(),
        label: "Weld".into(),
        family: EngineFamily::Surface,
        availability: EngineAvailability::Registered,
    }];
    let page = open(&mut app, "https://EXAMPLE.test:443/a");
    (app, page)
}

fn open(app: &mut App, address: &str) -> Uuid {
    app.update(Action::OpenAddress(address.into()));
    app.browser_command_target().unwrap().0
}

fn live(app: &mut App, page: Uuid) {
    let facts = ContentFacts {
        engine: ENGINE_GENET_LIVERY.into(),
        lane: ContentLane::Document,
        structure: None,
        lineage: None,
        capabilities: DocumentCapabilityFacts {
            page_zoom: CapabilityStatus::Supported,
            ..Default::default()
        },
    };
    app.content.note_live(page, Some(facts));
}

fn run(app: &mut App, command: Command) -> Vec<Effect> {
    app.update(Action::Site(command))
}

fn open_with(viewer: Option<&str>) -> Command {
    let (origin, viewer) = (SITE.into(), viewer.map(str::to_owned));
    Command::OpenWith { origin, viewer }
}

fn zoom(scale: Option<f32>) -> Command {
    let origin = SITE.into();
    Command::Zoom { origin, scale }
}

#[test]
fn a_site_s_engine_opens_all_its_pages_and_a_page_s_own_choice_wins() {
    let (mut app, member) = app();
    let mut rows = Vec::new();
    app.site_rows(&mut rows);
    let (_, action) = rows.into_iter().find(|(label, _)| label == WELD).unwrap();
    app.update(action);
    let mut store = pandect::NodeFacetStore::new();
    write_web_states(&mut store, &app.browser);
    app.browser = read_web_states(&store);
    let other = Uuid::new_v4();
    let viewer = |app: &App, page, address| app.page_or_site_viewer(page, address);
    assert_eq!(
        viewer(&app, other, "https://example.test/b").as_deref(),
        Some(ENGINE_WELD_CHROMIUM)
    );
    for address in [
        "http://example.test",
        "https://example.test:444/",
        "https://sub.example.test",
        "data:,text",
    ] {
        assert_eq!(viewer(&app, other, address), None);
    }
    app.browser.entry(member).viewer_override = Some(ENGINE_GENET_LIVERY.into());
    assert_eq!(
        viewer(&app, member, SITE).as_deref(),
        Some(ENGINE_GENET_LIVERY)
    );
    let offered = std::mem::take(&mut app.engine_inventory);
    assert_eq!(viewer(&app, other, SITE), None);
    assert!(run(&mut app, open_with(Some(ENGINE_WELD_CHROMIUM))).is_empty());
    app.engine_inventory = offered;
    run(&mut app, open_with(None));
    write_web_states(&mut store, &app.browser);
    assert!(read_web_states(&store).sites.is_empty());
    assert_eq!(
        viewer(&app, member, SITE).as_deref(),
        Some(ENGINE_GENET_LIVERY)
    );
}

#[test]
fn another_engine_starts_the_site_s_open_pages_again() {
    let (mut app, page) = app();
    let chosen = open(&mut app, "https://example.test/chosen");
    let closed = open(&mut app, "https://example.test/closed");
    let elsewhere = open(&mut app, "https://other.test/");
    app.browser.entry(chosen).viewer_override = Some(ENGINE_GENET_LIVERY.into());
    for open in [page, chosen, elsewhere] {
        live(&mut app, open);
    }
    app.content.note_closed(closed);
    let effects = run(&mut app, open_with(Some(ENGINE_WELD_CHROMIUM)));
    let started = effects.iter().filter_map(|effect| match effect {
        Effect::SpawnContent { node, .. } => Some(*node),
        _ => None,
    });
    assert_eq!(started.collect::<Vec<_>>(), [page]);
    assert!(effects.contains(&Effect::SaveSession));
}

#[test]
fn a_site_s_zoom_covers_its_pages_until_one_has_its_own() {
    let (mut app, page) = app();
    let own = open(&mut app, "https://example.test/own");
    let elsewhere = open(&mut app, "https://other.test/");
    for open in [page, own, elsewhere] {
        live(&mut app, open);
    }
    app.browser.entry(own).page_scale = Some(1.0);
    let scaled = |effects: Vec<Effect>| {
        let effects = effects.into_iter().filter_map(|effect| match effect {
            Effect::ScaleContent { node, scale } => Some((node, scale)),
            _ => None,
        });
        effects.collect::<Vec<_>>()
    };
    assert_eq!(scaled(run(&mut app, zoom(Some(1.5)))), [(page, 1.5)]);
    let scales = [page, own, elsewhere].map(|page| app.page_scale(page));
    assert_eq!(scales, [1.5, 1.0, 1.0]);

    assert_eq!(scaled(app.page_zoom_in(page)), [(page, 1.75)]);
    assert!(scaled(run(&mut app, zoom(Some(1.25)))).is_empty());
    assert_eq!(scaled(app.page_zoom_reset(page)), [(page, 1.25)]);
    assert_eq!(scaled(run(&mut app, zoom(None))), [(page, 1.0)]);
    assert!(app.browser.sites.is_empty());
}

#[test]
fn a_page_that_moves_to_another_site_takes_that_site_s_zoom() {
    let (mut app, page) = app();
    live(&mut app, page);
    run(&mut app, zoom(Some(1.5)));
    let moved = |app: &mut App, url: &str| {
        let (member, url) = (page, url.to_owned());
        app.update(Action::ContentNavigationCommitted { member, url })
    };
    let effects = moved(&mut app, "https://other.test/");
    let (node, scale) = (page, 1.0);
    assert!(effects.contains(&Effect::ScaleContent { node, scale }));
    let effects = moved(&mut app, "https://example.test/b");
    let scale = 1.5;
    assert!(effects.contains(&Effect::ScaleContent { node, scale }));
}

#[test]
fn a_site_answers_for_the_new_windows_its_pages_ask_for() {
    let (mut app, page) = app();
    let elsewhere = open(&mut app, "https://other.test/");
    let origin = SITE.into();
    let policy = NewWindows::Block;
    run(&mut app, Command::NewWindows { origin, policy });
    assert_eq!(app.new_windows(page), NewWindows::Block);
    assert_eq!(app.new_windows(elsewhere), NewWindows::Ask);
}

#[test]
fn site_settings_open_at_the_site_and_lead_back_to_the_list() {
    let (mut app, _) = app();
    let label = "Site settings: https://example.test";
    let mut offered = app.available_actions().into_iter();
    let (_, action) = offered.find(|(held, _)| held == label).unwrap();
    app.update(action);
    assert_eq!(app.shown_site(), Some(SITE));
    let pane = app.active_pane.unwrap();
    let kind = app.pane_content(pane).unwrap().kind_id();
    assert_eq!(kind.as_str(), crate::panes::kind::SETTINGS);
    assert_eq!(app.section_reveal(pane), Some(SECTION));
    app.clear_section_reveal();
    run(&mut app, Command::List);
    assert_eq!(app.shown_site(), None);
    assert_eq!(app.section_reveal(pane), Some(SECTION));
    run(
        &mut app,
        Command::Show(Some("https://OTHER.test/page".into())),
    );
    assert_eq!(app.shown_site(), Some("https://other.test"));
    assert_eq!(app.active_pane, Some(pane), "the open pane is used again");
}

#[test]
fn a_forgotten_site_loses_its_settings_here_and_the_rest_in_the_profile() {
    let (mut app, page) = app();
    live(&mut app, page);
    run(&mut app, zoom(Some(1.5)));
    let effects = run(&mut app, Command::Forget(SITE.into()));
    assert!(app.browser.sites.is_empty());
    assert_eq!(app.page_scale(page), PAGE_ZOOM_DEFAULT);
    let rest = Effect::EditProfile(ProfileEdit::ForgetSite(SITE.into()));
    assert!(effects.contains(&rest) && effects.contains(&Effect::SaveSession));
}

#[test]
fn a_site_on_the_map_lists_its_pages_and_is_there_once() {
    let (mut app, _) = app();
    open(&mut app, "https://other.test/");
    let nodes = |app: &App| app.graph_runtimes.graph().node_count();
    let before = nodes(&app);
    run(&mut app, Command::PutOnMap(SITE.into()));
    assert!(app.site_on_map(SITE));
    assert_eq!(nodes(&app), before + 1);
    run(&mut app, Command::PutOnMap(SITE.into()));
    assert_eq!(nodes(&app), before + 1);

    let site = origin_id(SITE);
    let address = format!("{ADDRESS_PREFIX}{SITE}");
    let held = app.member_address(site);
    assert_eq!(held, Some(address.as_str()));
    let view = app.node_view(site, &address).unwrap();
    assert_eq!(view.title.as_deref(), Some("example.test (site)"));
    let text = serde_json::to_string(&view.blocks).unwrap();
    assert!(text.contains("Pages on this map (1)"), "{text}");
    assert!(!text.contains("other.test"));
    let name = app.derive_session_name();
    assert!(!name.unwrap_or_default().contains("(site)"));

    let graph = app.graph_runtimes.active_graph();
    let canvas = app.graph_runtimes.canvas_mut(graph).unwrap();
    crate::content_classes::reconcile(canvas).unwrap();
    let class = periplus::FacetId::new(periplus::CLASS_FACET);
    assert_eq!(
        canvas.facets().get(&site, &class).cloned(),
        Some(SITE_CLASS.into())
    );
}
