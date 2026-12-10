// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Panes a saved layout may still name that this build no longer has. A
//! layout that holds one loads without it and keeps every other pane, rather
//! than failing and starting from the default panes. Retired: Trail (D47,
//! Overview holds history).

use serde_json::Value;
use workbench::TileId;

use super::{FrisketLayout, PaneNode};

/// The saved tag of each retired pane payload.
const RETIRED: &[&str] = &["Trail"];

/// Take every retired pane's payload, descriptor and view state out of one
/// saved layout's JSON, returning their pane ids so the tiles can follow.
pub(super) fn retire_in_json(layout: &mut Value) -> Vec<u64> {
    let Some(frame) = layout
        .pointer_mut("/root/Workspace")
        .and_then(Value::as_object_mut)
    else {
        return Vec::new();
    };
    let retired: Vec<String> = frame
        .get("panes")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, payload)| {
            payload
                .get(0)
                .and_then(Value::as_str)
                .is_some_and(|tag| RETIRED.contains(&tag))
        })
        .map(|(id, _)| id.clone())
        .collect();
    for table in ["panes", "descriptors", "view_states"] {
        if let Some(table) = frame.get_mut(table).and_then(Value::as_object_mut) {
            for id in &retired {
                table.remove(id);
            }
        }
    }
    retired.iter().filter_map(|id| id.parse().ok()).collect()
}

/// Remove the retired panes' tiles (a stack left empty collapses with them).
/// `None` when no pane is left at all.
pub(super) fn drop_tiles(mut layout: FrisketLayout, retired: &[u64]) -> Option<FrisketLayout> {
    if retired.is_empty() {
        return Some(layout);
    }
    let PaneNode::Workspace(frame) = &mut layout.root else {
        return Some(layout);
    };
    for id in retired {
        frame.workspace.take_tile(TileId(*id));
    }
    (!frame.workspace.tiles().is_empty()).then_some(layout)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use workbench::Edge;

    use super::super::store::{
        frame_layout_path, load_frisket_layout, load_lens_spaces, save_frisket_layout,
        save_lens_spaces,
    };
    use super::super::{FrisketId, GraphId, PaneContent, PaneId, PaneNode};
    use super::*;

    fn dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "turnstone-retired-panes-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn graph() -> GraphId {
        GraphId::from_uuid(uuid::Uuid::from_u128(1))
    }

    /// A Stage (Workbench, pane 0) with the Inspector drawer (pane 1); pane 2
    /// is a placeholder the test rewrites to the retired tag on disk, since
    /// the build has no way to construct one. `stacked` puts it in the
    /// Inspector's drawer; otherwise it is the drawer by itself.
    fn layout_with_placeholder(stacked: bool) -> FrisketLayout {
        let mut layout = FrisketLayout {
            id: FrisketId::new("content"),
            label: "content".into(),
            root: PaneNode::Leaf {
                pane_id: PaneId(0),
                content: PaneContent::Workbench,
                graph_id: graph(),
            },
        };
        let frame = layout.workspace_mut().unwrap();
        if stacked {
            assert!(frame.insert_beside(
                0,
                Edge::Right,
                1,
                "Inspect".into(),
                (PaneContent::Inspector, graph())
            ));
            assert!(frame.insert_in_stack(
                1,
                2,
                "Placeholder".into(),
                (PaneContent::Roster, graph())
            ));
        } else {
            assert!(frame.insert_beside(
                0,
                Edge::Right,
                2,
                "Placeholder".into(),
                (PaneContent::Roster, graph())
            ));
        }
        frame
            .view_states
            .insert(2, serde_json::json!({ "scroll": 3 }));
        layout
    }

    /// Rewrite pane 2's saved payload to the retired Trail tag.
    fn retire_pane_two(layout: &mut Value) {
        let payload = layout
            .pointer_mut("/root/Workspace/panes/2/0")
            .expect("pane 2 is saved");
        *payload = Value::from("Trail");
    }

    fn rewrite_saved(path: &std::path::Path, edit: impl Fn(&mut Value)) {
        let mut saved: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        edit(&mut saved["layout"]);
        fs::write(path, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
    }

    fn pane_ids(layout: &FrisketLayout) -> Vec<u64> {
        let frame = layout.outer_workspace().unwrap();
        let mut ids: Vec<u64> = frame.panes.keys().copied().collect();
        ids.sort_unstable();
        let mut tiles: Vec<u64> = frame.workspace.tiles().iter().map(|t| t.id.0).collect();
        tiles.sort_unstable();
        assert_eq!(ids, tiles, "every pane has a tile and every tile a pane");
        ids
    }

    #[test]
    fn a_frame_with_trail_stacked_in_the_drawer_loads_with_the_other_panes_intact() {
        let dir = dir("stacked");
        let saved = layout_with_placeholder(true);
        save_frisket_layout(&dir, &saved).unwrap();
        rewrite_saved(&frame_layout_path(&dir), retire_pane_two);

        let loaded = load_frisket_layout(&dir)
            .unwrap()
            .expect("the layout loads; it does not fall back to the default");
        assert_eq!(pane_ids(&loaded), vec![0, 1]);
        let frame = loaded.outer_workspace().unwrap();
        assert!(matches!(frame.panes[&0].0, PaneContent::Workbench));
        assert!(matches!(frame.panes[&1].0, PaneContent::Inspector));
        assert!(frame.view_states.is_empty(), "the retired pane's view state went with it");
        // The Stage and the Inspector's drawer keep their places.
        let workbench::TileTree::Split { children, .. } = frame.workspace.tiled() else {
            panic!("the Stage and its drawer stay split");
        };
        assert_eq!(children.len(), 2);
        let workbench::TileTree::Stack(drawer) = &children[1].tree else {
            panic!("the drawer is a stack");
        };
        assert_eq!(drawer.tabs.iter().map(|t| t.id.0).collect::<Vec<_>>(), vec![1]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_frame_whose_only_drawer_pane_was_trail_loads_as_the_stage_alone() {
        let dir = dir("only");
        save_frisket_layout(&dir, &layout_with_placeholder(false)).unwrap();
        rewrite_saved(&frame_layout_path(&dir), retire_pane_two);

        let loaded = load_frisket_layout(&dir).unwrap().expect("the layout loads");
        assert_eq!(pane_ids(&loaded), vec![0]);
        let frame = loaded.outer_workspace().unwrap();
        assert!(
            matches!(frame.workspace.tiled(), workbench::TileTree::Stack(stack) if stack.tabs.len() == 1),
            "the emptied drawer collapsed out of the tree"
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_frame_holding_only_trail_has_no_layout_to_restore() {
        let dir = dir("alone");
        let mut layout = layout_with_placeholder(false);
        layout.workspace_mut().unwrap().take(0);
        save_frisket_layout(&dir, &layout).unwrap();
        rewrite_saved(&frame_layout_path(&dir), retire_pane_two);
        assert!(load_frisket_layout(&dir).unwrap().is_none());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_window_layout_with_trail_loses_only_that_pane() {
        let dir = dir("lenses");
        let lenses = [Some(layout_with_placeholder(true)), None];
        save_lens_spaces(&dir, &lenses).unwrap();
        let path = dir.join(super::super::store::WINDOWS_FILE);
        rewrite_saved(&path, |layouts| retire_pane_two(&mut layouts[0]));

        let loaded = load_lens_spaces(&dir).unwrap().expect("the windows load");
        assert_eq!(loaded.len(), 2);
        assert_eq!(pane_ids(loaded[0].as_ref().unwrap()), vec![0, 1]);
        assert!(loaded[1].is_none());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_layout_without_a_retired_pane_is_unchanged() {
        let dir = dir("clean");
        let layout = layout_with_placeholder(true);
        save_frisket_layout(&dir, &layout).unwrap();
        let loaded = load_frisket_layout(&dir).unwrap().unwrap();
        assert_eq!(pane_ids(&loaded), vec![0, 1, 2]);
        fs::remove_dir_all(dir).ok();
    }
}
