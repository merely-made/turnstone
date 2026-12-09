// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use workbench::{ContentSource, TabStack, Tile, TileBranch};

fn tile(id: u64) -> Tile {
    Tile {
        id: TileId(id),
        title: format!("tile {id}"),
        content: ContentSource::Open {
            kind: "test".into(),
            id: id.to_string(),
        },
        accent: None,
    }
}

fn stack(ids: &[u64]) -> TileTree {
    TileTree::Stack(TabStack {
        tabs: ids.iter().copied().map(tile).collect(),
        active: 0,
    })
}

fn split(axis: SplitAxis, children: Vec<(f32, TileTree)>) -> TileTree {
    TileTree::Split {
        axis,
        children: children
            .into_iter()
            .map(|(fraction, tree)| TileBranch { fraction, tree })
            .collect(),
    }
}

/// Tiles 10 and up are drawer tools.
fn is_drawer(id: TileId) -> bool {
    id.0 >= 10
}

fn frame(width: f32, open: bool) -> DrawerFrame {
    DrawerFrame {
        area: (width, 600.0),
        divider: 1.0,
        overlay_open: open,
        overlay_rail: 0.0,
    }
}

#[test]
fn the_shipped_numbers_dock_at_900_with_the_rail_off_and_944_with_it_on() {
    let shipped = DrawerSettings::default();
    assert_eq!(shipped, DrawerSettings { width: 320.0, stage_floor: 580.0 });
    assert_eq!(drawer_state(899.0, 0.0, shipped), DrawerState::Overlay { width: 320.0 });
    assert_eq!(drawer_state(900.0, 0.0, shipped), DrawerState::Docked { width: 320.0 });
    let rail = ACTIVITY_RAIL_WIDTH;
    assert_eq!(drawer_state(943.0, rail, shipped), DrawerState::Overlay { width: 320.0 });
    assert_eq!(drawer_state(944.0, rail, shipped), DrawerState::Docked { width: 320.0 });
}

#[test]
fn a_wider_drawer_moves_the_dock_point_and_an_unmeetable_floor_never_docks() {
    let wide = DrawerSettings::from_stored(Some(400), None);
    assert!(!drawer_state(979.0, 0.0, wide).is_docked());
    assert!(drawer_state(980.0, 0.0, wide).is_docked());
    let floor = DrawerSettings::from_stored(None, Some(2400));
    assert!(!drawer_state(2560.0, 0.0, floor).is_docked());
    assert!(drawer_state(2720.0, 0.0, floor).is_docked());
}

#[test]
fn stored_numbers_are_held_to_their_ranges_and_an_overlay_fits_a_narrow_window() {
    let held = DrawerSettings::from_stored(Some(40), Some(9000));
    assert_eq!(held, DrawerSettings { width: 200.0, stage_floor: 2400.0 });
    assert_eq!(
        drawer_state(180.0, 0.0, DrawerSettings::default()),
        DrawerState::Overlay { width: 180.0 }
    );
    assert_eq!(
        drawer_state(f32::NAN, 0.0, DrawerSettings::default()),
        DrawerState::Overlay { width: 0.0 }
    );
}

#[test]
fn a_docked_drawer_is_its_set_width_at_any_window_width() {
    let tree = split(SplitAxis::Row, vec![(0.7, stack(&[1])), (0.3, stack(&[10, 11]))]);
    let snapshot = tree.clone();
    for window in [1024.0_f32, 1440.0, 2560.0] {
        let state = drawer_state(window, 0.0, DrawerSettings::default());
        let presentation = drawer_presentation(&tree, &is_drawer, state, frame(window, false));
        let shares = presentation.fractions(&[], 2).expect("root split is presented");
        let free = window - 1.0;
        let drawer = free * shares[1] / (shares[0] + shares[1]);
        assert!((drawer - 320.0).abs() < 0.01, "{window}: {drawer}");
        assert!(free - drawer >= 580.0);
        assert_eq!(presentation.stacks[0].anchor, TileId(10));
        assert!(presentation.stacks[0].collapsed.is_none());
    }
    assert_eq!(tree, snapshot);
}

#[test]
fn siblings_keep_their_saved_proportions_beside_a_docked_drawer() {
    let tree = split(
        SplitAxis::Row,
        vec![(0.2, stack(&[1])), (0.6, stack(&[2])), (0.2, stack(&[10]))],
    );
    let state = DrawerState::Docked { width: 320.0 };
    let presentation = drawer_presentation(&tree, &is_drawer, state, frame(1442.0, false));
    let shares = presentation.fractions(&[], 3).unwrap();
    assert!((shares[2] - 320.0).abs() < 0.01);
    assert!((shares[0] - 280.0).abs() < 0.01 && (shares[1] - 840.0).abs() < 0.01);
}

#[test]
fn a_nested_drawer_is_sized_against_its_own_split() {
    let inner = split(SplitAxis::Row, vec![(0.5, stack(&[2])), (0.5, stack(&[10]))]);
    let tree = split(SplitAxis::Column, vec![(0.5, stack(&[1])), (0.5, inner)]);
    let state = DrawerState::Docked { width: 320.0 };
    let presentation = drawer_presentation(&tree, &is_drawer, state, frame(1201.0, false));
    assert_eq!(presentation.fractions(&[1], 2), Some(&[880.0, 320.0][..]));
}

#[test]
fn below_the_dock_point_the_drawer_is_an_overlay_on_the_right_edge() {
    let tree = split(SplitAxis::Row, vec![(0.7, stack(&[1])), (0.3, stack(&[10, 11]))]);
    let state = drawer_state(800.0, 0.0, DrawerSettings::default());
    let presentation = drawer_presentation(&tree, &is_drawer, state, frame(800.0, true));
    // The folded drawer takes nothing: the Stage divides the whole split.
    assert_eq!(presentation.fractions(&[], 2), Some(&[1.0, 0.0][..]));
    let collapsed = presentation.stacks[0].collapsed.as_ref().unwrap();
    assert!(collapsed.open);
    assert_eq!(collapsed.rail_width, 0.0);
    let geometry = collapsed.drawer.unwrap();
    assert_eq!(geometry.trigger, (480.0, 0.0, 320.0, 0.0));
    assert_eq!(geometry.panel_size, (320.0, 600.0));
    assert_eq!(geometry.bounds, (0.0, 0.0, 800.0, 600.0));
    let closed = drawer_presentation(&tree, &is_drawer, state, frame(800.0, false));
    assert!(!closed.stacks[0].collapsed.as_ref().unwrap().open);
}

#[test]
fn nothing_is_presented_without_a_drawer_stack_or_where_width_is_not_its_own() {
    let state = DrawerState::Docked { width: 320.0 };
    let none = split(SplitAxis::Row, vec![(0.5, stack(&[1])), (0.5, stack(&[2]))]);
    let mixed = split(SplitAxis::Row, vec![(0.5, stack(&[1])), (0.5, stack(&[2, 10]))]);
    let alone = stack(&[10]);
    let column = split(SplitAxis::Column, vec![(0.5, stack(&[1])), (0.5, stack(&[10]))]);
    for tree in [none, mixed, alone, column] {
        let presentation = drawer_presentation(&tree, &is_drawer, state, frame(1440.0, false));
        assert_eq!(presentation, WorkbenchPresentation::default());
    }
}

#[test]
fn the_drawers_dividers_say_which_side_the_drawer_is_on() {
    let right = split(SplitAxis::Row, vec![(0.7, stack(&[1])), (0.3, stack(&[10, 11]))]);
    let left = split(SplitAxis::Row, vec![(0.3, stack(&[10, 11])), (0.7, stack(&[1]))]);
    let middle = split(
        SplitAxis::Row,
        vec![(0.3, stack(&[1])), (0.2, stack(&[10])), (0.5, stack(&[2]))],
    );
    let state = drawer_state(1440.0, 0.0, DrawerSettings::default());
    let found = |tree: &TileTree| {
        let presentation = drawer_presentation(tree, &is_drawer, state, frame(1440.0, false));
        drawer_dividers(tree, &presentation)
            .into_iter()
            .map(|d| (d.index, d.drawer_after))
            .collect::<Vec<_>>()
    };
    assert_eq!(found(&right), vec![(0, true)]);
    assert_eq!(found(&left), vec![(0, false)]);
    assert_eq!(found(&middle), vec![(0, true), (1, false)]);
    assert!(found(&stack(&[10])).is_empty(), "a lone drawer has none");
}
