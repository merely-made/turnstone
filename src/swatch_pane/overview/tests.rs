use kernel::geometry::PortablePoint;

use super::*;
use crate::app::scale_tests::linked_graph;
use crate::application::{STOCK, Selection};

const W: u32 = 480;
const H: u32 = 400;

fn map_of(pages: usize, buttons: usize) -> App {
    let mut app = App::test_stub();
    let settings = "[workspaces.main.settings]";
    let limited = format!("{settings}\n\"overview.buttons\" = \"{buttons}\"");
    let definition = STOCK.replace(settings, &limited);
    app.project = Selection::host(&definition)
        .unwrap()
        .prepare("start")
        .unwrap();
    let canvas = cartography::canvas::Canvas::with_graph(linked_graph(pages, 3));
    *app.graph_runtimes.active_canvas_mut() = canvas;
    spread(&mut app, 1.0);
    app
}

fn spread(app: &mut App, across: f32) {
    let canvas = app.graph_runtimes.active_canvas_mut();
    let width = (canvas.graph().node_count() as f32).sqrt().ceil();
    let at = |page: NodeKey| {
        let row = page.index() as f32;
        let (column, line) = (row % width, (row / width).floor());
        PortablePoint::new(40.0 * across * column, 40.0 * line)
    };
    let pages = canvas.graph().nodes();
    let places: Vec<_> = pages.map(|(page, _)| (page, at(page))).collect();
    canvas.set_physics_paused(true);
    canvas.land_paused_positions(&places);
}

fn select(app: &mut App, row: usize) {
    let id = page(app, row).id;
    let canvas = app.graph_runtimes.active_canvas_mut();
    canvas.set_selected_members(&[id]);
}

fn page(app: &App, row: usize) -> &kernel::graph::Node {
    let graph = app.graph_runtimes.graph();
    graph.get_node(NodeKey::new(row)).unwrap()
}

fn sync(pane: &mut SwatchPane, app: &App) {
    pane.sync(app, W as f32, H as f32);
}

fn shown(app: &App) -> SwatchPane {
    let mut pane = SwatchPane::new(GLOSS_MINIMAP);
    sync(&mut pane, app);
    let _ = pane.scene(W, H, 1.0);
    pane
}

fn dot(pane: &mut SwatchPane, row: usize) -> Option<(f32, f32)> {
    let swatch = &pane.runner.state().swatch;
    let size = Size {
        width: swatch.width as f32,
        height: swatch.height as f32,
    };
    let (left, top) = {
        let dom = pane.dom.borrow();
        let swatch = dom.all_with_class(dom.document(), "graph-canvas-swatch")[0];
        let picture = dom.dom_children(swatch).next()?;
        let (left, top, ..) = pane.layout.painted_rect(&dom, picture)?;
        (left, top)
    };
    let leaf = pane
        .registry
        .get_mut_as::<GraphCanvas>(&GLOSS_MINIMAP.leaf_key)?;
    let (x, y) = leaf.node_local_position(row, size)?;
    Some((left + x, top + y))
}

fn edits(pane: &SwatchPane) -> u64 {
    let dom = pane.dom.borrow();
    let (base, pending) = dom.pending_mutations();
    base + pending.len() as u64
}

fn buttons(pane: &SwatchPane) -> Vec<(Uuid, (f32, f32))> {
    let nodes = &pane.runner.state().swatch.graph.nodes;
    nodes.iter().map(|node| (node.id, node.position)).collect()
}

fn opened(intents: &[SwatchIntent]) -> Option<&str> {
    match intents {
        [SwatchIntent::Activate(SwatchActivate::Open(url))] => Some(url),
        _ => None,
    }
}

fn without_button(app: &App, pane: &SwatchPane) -> usize {
    let held = buttons(pane);
    let mut rows = 0..app.graph_runtimes.graph().node_count();
    rows.find(|row| held.iter().all(|(id, _)| *id != page(app, *row).id))
        .unwrap()
}

#[test]
fn a_small_map_has_a_button_for_every_page() {
    let app = map_of(12, 12);
    let mut pane = shown(&app);
    let pages: Vec<_> = (0..12).map(|row| page(&app, row).id).collect();
    let held: Vec<_> = buttons(&pane).into_iter().map(|(id, _)| id).collect();
    assert_eq!(held, pages);
    assert_eq!(pane.runner.state().swatch.label, "Graph minimap");
    let under_expand = 3;
    for row in (0..12).filter(|row| *row != under_expand) {
        let url = page(&app, row).url();
        let selector =
            taproot::Selector::class("graph-canvas-swatch-node").with_attr("data-key", url);
        let button = pane.resolve(&selector, [0.0, 0.0, W as f32, H as f32]);
        let (x, y) = button.unwrap();
        assert_eq!(opened(&pane.press(&app, x, y, W, H)), Some(url));
    }
}

#[test]
fn a_large_map_has_buttons_for_the_pages_that_matter_most() {
    let mut app = map_of(200, 12);
    select(&mut app, 150);
    let mut pane = shown(&app);
    let held: Vec<_> = buttons(&pane).into_iter().map(|(id, _)| id).collect();
    assert_eq!(held.len(), 12);
    let label = &pane.runner.state().swatch.label;
    assert_eq!(label, "Graph minimap, 12 of 200 pages");
    let row = |id: &Uuid| {
        let page = app.graph_runtimes.graph().get_node_key_by_id(*id);
        page.unwrap().index() as u32
    };
    let rows: Vec<_> = held.iter().map(row).collect();
    assert!(rows.is_sorted());
    assert!(rows.contains(&150));
    let outline = &pane.overview.as_ref().unwrap().outline;
    let mut links = [0; 200];
    for &(from, to) in outline.links() {
        links[from as usize] += 1;
        links[to as usize] += 1;
        if from == 150 || to == 150 {
            assert!(rows.contains(&(from + to - 150)));
        }
    }
    let most = links.iter().max();
    assert!(rows.iter().any(|row| links.get(*row as usize) == most));
    assert!((0..200).all(|row| dot(&mut pane, row).is_some()));
}

#[test]
fn a_press_reaches_a_page_that_has_no_button() {
    let app = map_of(200, 12);
    let mut pane = shown(&app);
    let row = without_button(&app, &pane);
    let (x, y) = dot(&mut pane, row).unwrap();
    let intents = pane.press(&app, x + 3.0, y - 3.0, W, H);
    assert_eq!(opened(&intents), Some(page(&app, row).url()));

    let app = map_of(2, 12);
    let mut pane = shown(&app);
    let (from, to) = (dot(&mut pane, 0).unwrap(), dot(&mut pane, 1).unwrap());
    let between = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    assert!(pane.press(&app, between.0, between.1, W, H).is_empty());
}

#[test]
fn moving_pages_change_the_picture_at_once_and_the_buttons_at_rest() {
    let mut app = map_of(200, 12);
    let mut pane = shown(&app);
    let (held, at, before) = (buttons(&pane), dot(&mut pane, 33), edits(&pane));
    spread(&mut app, 2.0);
    sync(&mut pane, &app);
    assert_ne!(dot(&mut pane, 33), at);
    assert_eq!(buttons(&pane), held);
    assert_eq!(edits(&pane), before);
    assert!(pane.wants_frame());

    sync(&mut pane, &app);
    assert_ne!(buttons(&pane), held);
    assert!(edits(&pane) > before);
    assert!(!pane.wants_frame());
    let _ = pane.scene(W, H, 1.0);
    let (held, before) = (buttons(&pane), edits(&pane));
    sync(&mut pane, &app);
    assert_eq!((buttons(&pane), edits(&pane)), (held, before));
}

#[test]
fn buttons_do_not_fall_behind_for_ever_while_pages_keep_moving() {
    let mut app = map_of(200, 12);
    let mut pane = shown(&app);
    let held = buttons(&pane);
    let caught_up = (1..=100).find(|step| {
        spread(&mut app, 1.0 + *step as f32 / 100.0);
        sync(&mut pane, &app);
        buttons(&pane) != held
    });
    assert_eq!(caught_up, Some(MOST_SYNCS_BEHIND + 1));
}

#[test]
fn hovering_the_picture_marks_a_page_without_touching_the_document() {
    let app = map_of(200, 12);
    let mut pane = shown(&app);
    let (row, before) = (without_button(&app, &pane), edits(&pane));
    let (x, y) = dot(&mut pane, row).unwrap();
    assert!(pane.hover(x, y, W, H));
    let hovered = pane.overview.as_ref().unwrap().hovered;
    assert_eq!(hovered, Some(NodeKey::new(row)));
    assert!(!pane.hover(x, y, W, H));
    assert!(pane.hover_leave());
    assert!(!pane.hover_leave());
    assert_eq!(edits(&pane), before);
}

#[test]
fn the_keyboard_stays_on_its_page_when_the_buttons_change() {
    let mut app = map_of(200, 12);
    let mut pane = shown(&app);
    let held = buttons(&pane)[5].0;
    let button = pane.button(5);
    pane.runner.set_focus(button);
    assert_eq!(pane.focused_button(), Some(5));
    select(&mut app, 0);
    sync(&mut pane, &app);
    let now = pane.focused_button().unwrap();
    assert_ne!(now, 5);
    assert_eq!(buttons(&pane)[now].0, held);
}
