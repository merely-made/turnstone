use super::*;
use cambium::{Key, KeyEvent, NamedKey};

const VIEW: (u32, u32) = (512, 300);

fn long_grid(rows: usize) -> RosterGrid {
    let mut grid = RosterGrid::new();
    grid.runner.update(|state| {
        state.rows.nodes = Some((0..rows).map(|at| row(&format!("page{at:04}"))).collect());
        state.viewport_w = VIEW.0 as f32;
        state.viewport_h = VIEW.1 as f32;
    });
    settle(&mut grid);
    grid
}

fn settle(grid: &mut RosterGrid) {
    for _ in 0..3 {
        let _ = grid.scene(VIEW.0, VIEW.1, 1.0);
        let height = grid.content_height().expect("a laid out Roster");
        if grid.runner.state().fits(height) {
            return;
        }
        grid.runner.update(|state| state.fit(height));
    }
    panic!("the Roster's height did not settle");
}

fn press(grid: &mut RosterGrid, key: NamedKey, control: bool) -> Vec<RosterAction> {
    let mut event = KeyEvent::new(Key::Named(key));
    event.mods.ctrl = control;
    let actions = grid.key_inline(event);
    settle(grid);
    actions
}

fn tab_into_the_rows(grid: &mut RosterGrid) {
    for _ in 0..8 {
        press(grid, NamedKey::Tab, false);
        let in_rows = grid.inline_focus().is_some_and(|node| {
            grid.dom.borrow().attribute(
                node,
                &layout_dom_api::Namespace::default(),
                &layout_dom_api::LocalName::from("role"),
            ) == Some("columnheader")
        });
        if in_rows {
            return;
        }
    }
    panic!("Tab never reached the rows");
}

fn address_of(grid: &RosterGrid, url: &str) -> Option<(f32, f32)> {
    let cell = taproot::Selector::class("roster-cell").containing(url);
    grid.resolve(&cell, [0.0, 0.0, VIEW.0 as f32, VIEW.1 as f32])
}

fn app_with_pages(pages: usize) -> App {
    let mut app = App::test_stub();
    let graph = app.graph_for_pane(app.default_graph_pane()).unwrap();
    let canvas = app.graph_runtimes.canvas_mut(graph).unwrap();
    canvas.ingest_graph(|graph| {
        for at in 0..pages {
            kernel::graph::apply::add_node(
                graph,
                None,
                format!("https://page{at:04}.example/"),
                kernel::geometry::PortablePoint::zero(),
            );
        }
        true
    });
    app
}

#[test]
fn the_wheel_reaches_the_last_row_and_the_bar_follows_the_rows() {
    let mut grid = long_grid(500);
    let last = "https://page0499/";
    assert_eq!(address_of(&grid, last), None);
    assert_eq!(grid.runner.state().overflow().unwrap().0, 0.0);

    grid.scroll_by(0.0, 1.0e6);
    settle(&mut grid);
    let (scrolled, hidden) = grid.runner.state().overflow().unwrap();
    assert_eq!(scrolled, hidden);
    let (x, y) = address_of(&grid, last).expect("the last row is drawn");
    assert!(y > 0.0 && y < VIEW.1 as f32, "the last row sits at {y}");
    assert_eq!(
        grid.click(x, y, VIEW.0, VIEW.1),
        vec![RosterAction::Navigate(last.into())]
    );

    grid.scroll_by(0.0, -1.0e6);
    settle(&mut grid);
    assert_eq!(grid.runner.state().overflow().unwrap().0, 0.0);
    assert!(address_of(&grid, "https://page0000/").is_some());
}

#[test]
fn keys_move_through_the_rows_and_enter_opens_the_focused_one() {
    let mut grid = long_grid(500);
    tab_into_the_rows(&mut grid);
    press(&mut grid, NamedKey::ArrowDown, false);
    assert_eq!(
        press(&mut grid, NamedKey::Enter, false),
        vec![RosterAction::Navigate("https://page0000/".into())]
    );
    press(&mut grid, NamedKey::End, true);
    let last = "https://page0499/";
    assert!(address_of(&grid, last).is_some(), "Ctrl+End shows the last row");
    assert_eq!(
        press(&mut grid, NamedKey::Enter, false),
        vec![RosterAction::Navigate(last.into())]
    );
    press(&mut grid, NamedKey::PageUp, false);
    press(&mut grid, NamedKey::ArrowUp, false);
    let opened = press(&mut grid, NamedKey::Enter, false);
    let RosterAction::Navigate(url) = &opened[0] else {
        panic!("Enter opens a page")
    };
    assert!(address_of(&grid, url).is_some(), "{url} is on screen");
    assert!(url.as_str() < "https://page0495/", "PageUp moved a page: {url}");
}

#[test]
fn an_unchanged_graph_keeps_its_rows_and_an_edit_reads_them_again() {
    let mut app = app_with_pages(40);
    let pane = app.default_graph_pane();
    let mut grid = RosterGrid::new();
    let sync = |grid: &mut RosterGrid, app: &App| {
        grid.sync(app, pane, VIEW.0 as f32, VIEW.1 as f32);
        let _ = grid.scene(VIEW.0, VIEW.1, 1.0);
        nodes(grid).as_ptr()
    };
    let first = sync(&mut grid, &app);
    let member = nodes(&grid)[7].member;
    assert_eq!(nodes(&grid).len(), 40);
    assert_eq!(sync(&mut grid, &app), first);
    app.graph_pane_select_member(pane, member);
    assert_eq!(sync(&mut grid, &app), first, "a selection keeps the rows");
    assert_eq!(grid.runner.state().selected_nodes(), [member]);

    let graph = app.graph_for_pane(pane).unwrap();
    let canvas = app.graph_runtimes.canvas_mut(graph).unwrap();
    assert!(canvas.set_node_title_for(member, "Aardvark".into()));
    assert_ne!(sync(&mut grid, &app), first, "a new title reads them again");
    assert_eq!(nodes(&grid)[0].title, "Aardvark");
}

#[test]
fn the_measured_height_settles_after_one_more_frame() {
    let app = app_with_pages(60);
    let pane = app.default_graph_pane();
    for scale in [1.0, 1.5] {
        let mut grid = RosterGrid::new();
        let mut frames = 0;
        loop {
            grid.sync(&app, pane, VIEW.0 as f32 / scale, VIEW.1 as f32 / scale);
            let _ = grid.scene(VIEW.0, VIEW.1, scale);
            frames += 1;
            let height = grid.content_height().unwrap();
            if grid.runner.state().fits(height) {
                assert!((height - VIEW.1 as f32 / scale).abs() < 1.0, "{height}");
                break;
            }
            assert!(frames < 3, "still settling at scale {scale}");
        }
    }
}
