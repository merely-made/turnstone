use super::*;
use crate::panes::roster::{RosterGraphSource, TABLE_TAB, roster_spec};
use incipit::roster::RosterRow;
use layout_dom_api::LayoutDom;

#[test]
fn inline_roster_uses_shared_fragments_and_preserves_owner_across_windows() {
    use layout_dom_api::LayoutDomMut;
    use workbench::{ContentSource, Tile, TileId, TileTree, Workspace};
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mount = cambium::RetainedMount::new(dom.clone());
    let mut grid = RosterGrid::new_in(Some(mount.clone()));
    grid.runner.update(|state| {
        state.rows.nodes = Some(vec![row("alpha"), row("beta")]);
        state.viewport_w = 512.0;
        state.viewport_h = 400.0;
    });
    let root = grid.runner.root();
    let window = dom.borrow_mut().create_element(cambium::html_qual("div"));
    let document = dom.borrow().document();
    dom.borrow_mut().append_child(document, window);
    let mut frame = crate::frame_controls::FrameControls::new_at(dom.clone(), window);
    let tile = Tile {
        id: TileId(7),
        title: "Roster".into(),
        accent: None,
        content: ContentSource::Open {
            kind: "roster".into(),
            id: "7".into(),
        },
    };
    let mut workspace = Workspace::new(TileTree::single(tile));
    frame.set_mounts([(TileId(7), mount.clone())].into());
    frame.sync(11, workspace.clone(), Some(TileId(7)));
    let layout = Rc::new(RefCell::new(crate::ui::RetainedLayout::new_at(Some(
        window,
    ))));
    grid.bind_inline(&layout);
    let sheet = format!(
        "{} {}",
        crate::ui::cambium_shell_sheet(),
        cambium::FRISKET_CSS
    );
    let scene = layout
        .borrow_mut()
        .scene(&mut dom.borrow_mut(), &sheet, 512, 480);
    assert!(
        !scene.ops.is_empty(),
        "the shared scene paints actual body content"
    );
    let (x, y) = grid
        .inline_selector(&taproot::Selector::class("tab").containing("Links"))
        .unwrap()
        .unwrap();
    grid.click(x, y, 512, 400);
    assert_eq!(grid.selected_tab().0, 1);
    assert_eq!(grid.runner.root(), root);

    frame.set_mounts(Default::default());
    dom.borrow_mut().collect([]);
    assert!(dom.borrow().is_live(root));
    assert_eq!(grid.selected_tab().0, 1);
    frame.set_mounts([(TileId(7), mount.clone())].into());

    workspace.apply(
        &workbench::FloatEvent::Float {
            tile: TileId(7),
            rect: workbench::RelativeRect {
                x: 0.2,
                y: 0.2,
                width: 0.65,
                height: 0.65,
            },
        }
        .into(),
    );
    frame.sync(11, workspace.clone(), Some(TileId(7)));
    layout
        .borrow_mut()
        .scene(&mut dom.borrow_mut(), &sheet, 512, 480);
    assert_eq!(
        grid.selected_tab().0,
        1,
        "floating preserves actual widget state"
    );
    assert_eq!(grid.runner.root(), root);
    assert!(
        dom.borrow().is_live(root),
        "actual body survives the float rebuild"
    );

    grid.unbind_inline();
    assert!(
        !grid.scene(512, 400, 1.0).ops.is_empty(),
        "the same scoped owner can render a legacy station"
    );
    assert_eq!(grid.runner.root(), root);
    assert_eq!(grid.selected_tab().0, 1);
    grid.bind_inline(&layout);

    let next_window = dom.borrow_mut().create_element(cambium::html_qual("div"));
    dom.borrow_mut().append_child(document, next_window);
    let mut destination = crate::frame_controls::FrameControls::new_at(dom.clone(), next_window);
    destination.set_mounts([(TileId(7), mount.clone())].into());
    destination.sync(11, workspace, Some(TileId(7)));
    frame.set_mounts(Default::default());
    assert!(cambium_rootstock::WindowDom::new(&dom.borrow(), next_window).contains(root));
    assert!(!cambium_rootstock::WindowDom::new(&dom.borrow(), window).contains(root));
    assert_eq!(grid.selected_tab().0, 1);
    assert_eq!(grid.runner.root(), root);
    let destination_layout = Rc::new(RefCell::new(crate::ui::RetainedLayout::new_at(Some(
        next_window,
    ))));
    grid.bind_inline(&destination_layout);
    destination_layout
        .borrow_mut()
        .scene(&mut dom.borrow_mut(), &sheet, 640, 480);
    assert!(
        grid.inline_selector(&taproot::Selector::class("tab").containing("Nodes"))
            .unwrap()
            .is_some()
    );
}

fn row(title: &str) -> RosterRow {
    RosterRow {
        member: uuid::Uuid::new_v4(),
        title: title.to_string(),
        content_type: Some("text/html".into()),
        section_header: None,
        url: format!("https://{title}/"),
    }
}

fn nodes(grid: &RosterGrid) -> &[RosterRow] {
    grid.runner.state().rows.nodes.as_deref().unwrap_or_default()
}

fn grid_with_rows() -> RosterGrid {
    let mut g = RosterGrid::new();
    g.runner.update(|state| {
        state.rows.nodes = Some(vec![row("alpha"), row("beta"), row("gamma")]);
        state.viewport_w = 512.0;
        state.viewport_h = 600.0;
    });
    let _ = g.scene(512, 600, 1.0);
    g
}

#[test]
fn current_page_marker_moves_independently_of_the_selected_roster_row() {
    let mut grid = grid_with_rows();
    for (current, title) in [(Some(1), "beta"), (Some(0), "alpha"), (None, "")] {
        let members: Vec<_> = nodes(&grid).iter().map(|row| row.member).collect();
        grid.runner.update(|state| {
            state.selection.read(&members[..1]);
            state.current_page = current.map(|index: usize| members[index]);
        });
        let _ = grid.scene(512, 600, 1.0);
        let dom = grid.dom.borrow();
        assert_eq!(
            dom.all_with_class(dom.document(), "grid-row-selected")
                .len(),
            1
        );
        let markers = dom.all_with_class(dom.document(), "current-page");
        assert_eq!(markers.len(), usize::from(current.is_some()));
        if let Some(index) = current {
            let name = taproot::Selector::class("current-page").containing(title);
            assert_eq!(taproot::matching_classes(&dom, &name).len(), 1);
            assert_eq!(nodes(&grid)[index].url, format!("https://{title}/"));
        }
    }
}

#[test]
fn roster_focus_highlight_keeps_layout_current() {
    use layout_dom_api::LayoutDomMut;

    let mut grid = grid_with_rows();
    grid.runner.focus_traverse(true);
    let focused_node = grid.inline_focus().expect("Roster runner has focus");
    let _ = grid.scene(512, 600, 1.0);
    assert!(grid.layout.has_current_snapshot(&grid.dom.borrow()));

    let marker = || cambium::attr_qual("data-roster-focus");
    grid.dom
        .borrow_mut()
        .set_attribute(focused_node, marker(), "true");
    assert!(!grid.layout.has_current_snapshot(&grid.dom.borrow()));
    grid.dom
        .borrow_mut()
        .remove_attribute(focused_node, marker());

    let baseline = grid.scene(512, 600, 1.0).snapshot_json();
    assert!(grid.layout.has_current_snapshot(&grid.dom.borrow()));

    grid.show_focus(true);
    assert!(
        grid.layout.has_current_snapshot(&grid.dom.borrow()),
        "showing focus alone invalidated the retained layout"
    );
    let focused = grid.scene(512, 600, 1.0).snapshot_json();
    assert_ne!(baseline, focused, "focus should change paint");

    grid.show_focus(false);
    assert!(grid.layout.has_current_snapshot(&grid.dom.borrow()));
    assert_eq!(baseline, grid.scene(512, 600, 1.0).snapshot_json());
}

#[test]
fn projection_table_keyboard_sort_and_return_are_published() {
    use accesskit::{Role, SortDirection};
    use cambium::projection_table::{CellContent, ProjectionTable};
    use cambium::{Key, KeyEvent, NamedKey};

    fn focused(grid: &mut RosterGrid) -> accesskit::Node {
        grid.show_focus(true);
        assert!(!grid.scene(512, 600, 1.0).ops.is_empty());
        let dom = grid.dom.borrow();
        let focus = grid.inline_focus().expect("Roster runner has focus");
        assert_eq!(grid.focus_highlight(), Some(focus));
        let (tree, _) = grid
            .layout
            .accessibility_tree(&dom, Some(focus))
            .expect("laid out Roster accessibility tree");
        tree.nodes
            .into_iter()
            .find_map(|(id, node)| (id == tree.focus).then_some(node))
            .expect("focused node was published")
    }

    let mut grid = grid_with_rows();
    let graph = crate::panes::GraphId::new();
    grid.runner.update(|state| {
        state.source = Some(RosterGraphSource {
            id: graph,
            revision: 1,
            content_revision: 1,
        });
    });
    grid.key_inline(KeyEvent::new(Key::Named(NamedKey::Tab)));
    assert_eq!(focused(&mut grid).role(), Role::Tab);
    grid.key_inline(KeyEvent::new(Key::Named(NamedKey::End)));
    assert_eq!(grid.selected_tab(), (TABLE_TAB, "Table"));
    let opening_tab = grid.inline_focus().expect("selected Table tab has focus");
    grid.runner.update(RosterState::sync_projection);
    assert!(grid.runner.state().projection.table.is_some());

    grid.key_inline(KeyEvent::new(Key::Named(NamedKey::Tab)));
    let header = focused(&mut grid);
    assert_eq!(header.role(), Role::ColumnHeader);
    assert_eq!(header.label(), Some("Title"));
    assert_eq!(header.column_index(), Some(0));
    grid.key_inline(KeyEvent::new(Key::Named(NamedKey::ArrowDown)));
    let cell = focused(&mut grid);
    assert_eq!(cell.role(), Role::GridCell);
    assert_eq!(cell.column_index(), header.column_index());
    grid.key_inline(KeyEvent::new(Key::Named(NamedKey::ArrowUp)));
    for (direction, first) in [
        (SortDirection::Ascending, "alpha"),
        (SortDirection::Descending, "gamma"),
    ] {
        grid.key_inline(KeyEvent::new(Key::Named(NamedKey::Enter)));
        assert_eq!(focused(&mut grid).sort_direction(), Some(direction));
        let table: &ProjectionTable = grid.runner.state().projection.table.as_ref().unwrap();
        assert_eq!(table.cell(0, 0), CellContent::Text(first.into()));
    }
    let mut back = KeyEvent::new(Key::Named(NamedKey::Tab));
    back.mods.shift = true;
    grid.key_inline(back);
    assert_eq!(grid.inline_focus(), Some(opening_tab));
    assert_eq!(focused(&mut grid).role(), Role::Tab);
}

#[test]
fn grid_dom_is_hit_testable() {
    let g = grid_with_rows();
    let d = g.dom.borrow();
    assert!(
        crate::ui::hit_test(
            &d,
            crate::ui::cambium_shell_sheet(),
            512,
            600,
            20.0,
            grid_row_center_y(0),
        )
        .is_some(),
        "a point inside the grid's first row must hit a DOM node"
    );
}

#[test]
fn a_roster_cell_resolves_by_text() {
    let g = grid_with_rows();
    let selector = taproot::Selector::class("roster-cell").containing("alpha");
    let hit = g.resolve(&selector, [0.0, 0.0, 512.0, 600.0]);
    assert!(
        matches!(
            g.inline_selector(&selector),
            Err("multiple visible body targets match")
        ),
        "the title and address both contain alpha, so the shell refuses ambiguity"
    );
    let address = taproot::Selector::class("roster-cell").containing("https://alpha/");
    assert_eq!(
        g.inline_selector(&address).expect("retained selector"),
        g.resolve(&address, [0.0, 0.0, 512.0, 600.0]),
        "a unique address uses the same standalone pane paint in both routes"
    );
    let d = g.dom.borrow();
    let cells = d.all_with_class(d.document(), "roster-cell");
    assert!(
        hit.is_some(),
        "roster-cell 'alpha' must resolve; {} roster-cell elements in the DOM",
        cells.len()
    );
}

#[test]
fn a_row_in_a_long_narrow_roster_navigates_to_its_own_url() {
    const PANE_W: f32 = 254.0;
    const PANE_H: f32 = 600.0;
    let mut g = RosterGrid::new();
    let mut rows = vec![row("Reader page"), row("shared.html")];
    rows.push(RosterRow {
        member: uuid::Uuid::new_v4(),
        title: "field.djot".into(),
        content_type: Some("text/djot".into()),
        section_header: None,
        url: "knot://ff23f774bd2cb1adfe0887e3f8701ab195e925c0e9082573fb3f1d2e60070fb6/field.djot"
            .into(),
    });
    rows.extend((0..12).map(|i| row(&format!("node{i}"))));
    let want = rows[2].url.clone();
    g.runner.update(|state| {
        state.rows.nodes = Some(rows);
        state.viewport_w = PANE_W;
        state.viewport_h = PANE_H;
    });
    g.scene(PANE_W as u32, PANE_H as u32, 1.0);

    let point = g
        .resolve(
            &taproot::Selector::class("roster-cell").containing("field.djot"),
            [0.0, 0.0, PANE_W, PANE_H],
        )
        .expect("the row resolves through taproot");
    assert!(
        point.0 < PANE_W,
        "the resolved point must fall inside the pane, not on the overhanging              Address column: x={} pane width {PANE_W}",
        point.0
    );

    let actions = g.click(point.0, point.1, PANE_W as u32, PANE_H as u32);
    assert_eq!(
        actions,
        vec![RosterAction::Navigate(want)],
        "clicking where the row resolved must navigate to that row's url"
    );
}

#[test]
fn tablist_height_matches_the_sheet() {
    let g = grid_with_rows();
    let d = g.dom.borrow();
    let inside = crate::ui::hit_test(
        &d,
        crate::ui::cambium_shell_sheet(),
        512,
        600,
        20.0,
        crate::ui::TABLIST_HEIGHT - 2.0,
    );
    let below = crate::ui::hit_test(
        &d,
        crate::ui::cambium_shell_sheet(),
        512,
        600,
        20.0,
        crate::ui::TABLIST_HEIGHT + 2.0,
    );
    assert!(inside.is_some(), "the strip must fill its declared height");
    assert_ne!(
        inside,
        below,
        "the strip must END at its declared height: {}px hits the same node as \
             the row below it, so the sheet and TABLIST_HEIGHT have drifted",
        crate::ui::TABLIST_HEIGHT
    );
}

#[test]
fn clicking_a_tab_switches_the_body() {
    let mut g = grid_with_rows();
    assert_eq!(g.selected_tab(), (0, "Nodes"));
    let (x, y) = g
        .resolve(
            &taproot::Selector::class("tab").containing("Links"),
            [0.0, 0.0, 512.0, 600.0],
        )
        .expect("the strip must draw a Links tab");
    g.click(x, y, 512, 600);
    assert_eq!(
        g.selected_tab(),
        (1, "Links"),
        "clicking the Links tab must select it"
    );
    let d = g.dom.borrow();
    assert!(
        d.all_with_class(d.document(), "grid").is_empty(),
        "the Links tab has no gatherer, so no grid may remain under it"
    );
    assert!(
        !d.all_with_class(d.document(), "pane-empty").is_empty(),
        "a gatherer-less tab must say so rather than draw an empty grid"
    );
}

#[test]
fn two_roster_runners_keep_independent_selection() {
    let mut first = grid_with_rows();
    let second = grid_with_rows();
    let (x, y) = first
        .resolve(
            &taproot::Selector::class("tab").containing("Links"),
            [0.0, 0.0, 512.0, 600.0],
        )
        .expect("the first runner draws a Links tab");

    first.click(x, y, 512, 600);

    assert_eq!(first.selected_tab(), (1, "Links"));
    assert_eq!(second.selected_tab(), (0, "Nodes"));
}

#[test]
fn every_tab_is_drawn_in_the_strip() {
    let g = grid_with_rows();
    let mut last_x = 0.0;
    for label in ROSTER_TABS {
        let (x, y) = g
            .resolve(
                &taproot::Selector::class("tab").containing(label),
                [0.0, 0.0, 512.0, 600.0],
            )
            .unwrap_or_else(|| panic!("the strip must draw a {label} tab"));
        assert!(x > last_x, "tabs must run left to right: {label} at {x}");
        assert!(
            y > 0.0 && y < crate::ui::TABLIST_HEIGHT,
            "{label}'s centre ({y}) must sit inside the strip"
        );
        last_x = x;
    }
}

#[test]
fn roster_columns_fit_narrow_and_wide_viewports_without_overhang() {
    for pane_w in [254.0_f32, 320.0, 512.0, 960.0] {
        let spec = roster_spec(pane_w);
        let total: f32 = spec.columns.iter().map(|c| c.width).sum();
        assert!(
            (total - pane_w).abs() <= 1.0,
            "columns ({total}px) must fit viewport ({pane_w}px)"
        );
    }
}

#[test]
fn links_tab_renders_rows_and_subgraphs_waits_for_a_source() {
    let mut app = App::test_stub();
    app.update(crate::action::Action::OpenAddress(
        "https://alpha.example".into(),
    ));
    let a = app.graph_runtimes.focused_member().unwrap();
    app.update(crate::action::Action::OpenAddress(
        "https://beta.example".into(),
    ));
    let b = app.graph_runtimes.focused_member().unwrap();
    let graph_id = app.graph_for_pane(app.default_graph_pane()).unwrap();
    app.graph_runtimes
        .canvas_mut(graph_id)
        .unwrap()
        .ingest_graph(|graph| {
            let from = graph.get_node_key_by_id(a).unwrap();
            let to = graph.get_node_key_by_id(b).unwrap();
            graph
                .try_assert_relation_statement(
                    from,
                    to,
                    mere::model::SemanticStatementSpec {
                        predicate: kernel::workspace::iri(mere::profile::core::ids::REL_CITES)
                            .into(),
                        label: None,
                        graph_scope: mere::model::GraphScope::Default,
                        provenance_iri: None,
                        asserted_at_ms: None,
                        basis: Default::default(),
                    },
                )
                .unwrap();
            true
        });
    let mut g = RosterGrid::new();
    g.sync(&app, app.default_graph_pane(), 512.0, 600.0);
    g.scene(512, 600, 1.0);
    for (tab_idx, label, grids) in [(1, "Links", 1), (2, "Subgraphs", 1)] {
        g.scene(512, 600, 1.0);
        let (x, y) = g
            .resolve(
                &taproot::Selector::class("tab").containing(label),
                [0.0, 0.0, 512.0, 600.0],
            )
            .unwrap_or_else(|| panic!("missing {label} tab"));
        g.click(x, y, 512, 600);
        assert_eq!(g.selected_tab(), (tab_idx, label));
        g.sync(&app, app.default_graph_pane(), 512.0, 600.0);
        let d = g.dom.borrow();
        assert_eq!(
            d.all_with_class(d.document(), "grid").len(),
            grids,
            "{label}: each tab must project its bound graph"
        );
    }
}

#[test]
fn portable_roster_click_keeps_member_and_refuses_a_different_owner_or_revision() {
    use crate::panes::roster::{RosterInput, RosterTarget};

    let mut app = App::test_stub();
    app.update(crate::action::Action::OpenAddress(
        "https://alpha.example".into(),
    ));
    let graph_id = app.graph_for_pane(app.default_graph_pane()).unwrap();
    let canvas = app.graph_runtimes.canvas(graph_id).unwrap();
    let graph = canvas.graph();
    let member = app.graph_runtimes.focused_member().unwrap();
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut state = roster::RosterState::new(());
    let input = RosterInput {
        id: graph_id,
        canvas,
        selection: &[member],
        current_page: None,
        subgraphs: None,
    };
    state.sync(Some(input), 512.0, 512.0);
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        |state| {
            roster::view(
                state,
                Box::new(cambium::el("div", ())),
                std::convert::identity,
            )
        },
        state,
    );
    let cell = taproot::matching_classes(
        &dom.borrow(),
        &taproot::Selector::class("roster-cell").containing("alpha.example"),
    )
    .into_iter()
    .next()
    .expect("an admitted node cell");
    let mut clicked: Vec<RosterTarget> = runner.dispatch_click(cell, PointerClick::at((8.0, 8.0)));
    assert_eq!(clicked.len(), 1);
    let mut target = clicked.pop().unwrap();
    assert_eq!(target.member, member);
    assert!(target.matches(graph_id, graph));
    assert!(!target.matches(crate::panes::GraphId::new(), graph));
    target.source.as_mut().unwrap().revision += 1;
    assert!(!target.matches(graph_id, graph));

    runner.update(|state| state.tabs.selected = 2);
    assert!(
        !taproot::matching_classes(
            &dom.borrow(),
            &taproot::Selector::class("pane-empty").containing("subgraph index"),
        )
        .is_empty()
    );
}

#[path = "rows_tests.rs"]
mod rows_tests;
