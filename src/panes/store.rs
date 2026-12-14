// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Versioned shared-Workspace sidecars beside graph.json. The frame.json and
//! windows.json before them are refused by name when nothing replaced them.

#[cfg(test)]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::panes::FrisketLayout;

/// The primary layout.
pub const FRAME_FILE: &str = "workspace.json";
const OLD_FRAME_FILE: &str = "frame.json";
pub const WINDOWS_FILE: &str = "window-workspaces.json";
const OLD_WINDOWS_FILE: &str = "windows.json";

use super::retired_panes::{drop_tiles, retire_in_json};
use super::workspace_store::{invalid, load_retiring, refuse_old_form, write};

/// Panes saved in a form this build does not read. Opening without them would
/// start on the default panes, and the next save would lose the old ones.
pub fn refuse_old_panes(session_dir: &Path) -> Result<(), String> {
    refuse_old_form(session_dir, FRAME_FILE, OLD_FRAME_FILE)?;
    refuse_old_form(session_dir, WINDOWS_FILE, OLD_WINDOWS_FILE)
}
fn canonical(layout: &FrisketLayout) -> io::Result<FrisketLayout> {
    let mut layout = layout.clone();
    layout.adopt_workspace().map_err(invalid)?;
    layout.outer_workspace().map_err(invalid)?;
    Ok(layout)
}
pub fn frame_layout_path(session_dir: &Path) -> PathBuf {
    session_dir.join(FRAME_FILE)
}
pub fn save_frisket_layout(session_dir: &Path, layout: &FrisketLayout) -> io::Result<()> {
    write(&frame_layout_path(session_dir), canonical(layout)?)
}
pub fn load_frisket_layout(session_dir: &Path) -> io::Result<Option<FrisketLayout>> {
    load_retiring(
        session_dir,
        FRAME_FILE,
        retire_in_json,
        |layout: FrisketLayout, retired| {
            drop_tiles(layout, &retired)
                .map(|layout| canonical(&layout))
                .transpose()
        },
    )
}
pub fn save_lens_spaces(session_dir: &Path, lenses: &[Option<FrisketLayout>]) -> io::Result<()> {
    let canonical: Vec<_> = lenses
        .iter()
        .map(|layout| layout.as_ref().map(canonical).transpose())
        .collect::<io::Result<_>>()?;
    write(&session_dir.join(WINDOWS_FILE), canonical)
}
pub fn load_lens_spaces(session_dir: &Path) -> io::Result<Option<Vec<Option<FrisketLayout>>>> {
    load_retiring(
        session_dir,
        WINDOWS_FILE,
        |lenses: &mut serde_json::Value| {
            lenses
                .as_array_mut()
                .into_iter()
                .flatten()
                .map(retire_in_json)
                .collect::<Vec<_>>()
        },
        |lenses: Vec<Option<FrisketLayout>>, retired: Vec<Vec<u64>>| {
            lenses
                .into_iter()
                .zip(retired.iter())
                .map(|(layout, retired)| {
                    layout
                        .and_then(|layout| drop_tiles(layout, retired))
                        .map(|layout| canonical(&layout))
                        .transpose()
                })
                .collect::<io::Result<Vec<_>>>()
                .map(Some)
        },
    )
}

#[cfg(test)]
mod tests {
    use crate::panes::{FrisketId, GraphId, InsertSide, PaneContent, PaneId, PaneNode};

    use super::*;

    fn temp_session_dir(label: &str) -> PathBuf {
        let pid = std::process::id();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("turnstone-frame-store-test-{label}-{pid}-{nanos}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_layout() -> FrisketLayout {
        let mut layout = FrisketLayout {
            id: FrisketId::new("content"),
            label: "content".into(),
            root: PaneNode::Leaf {
                pane_id: PaneId(0),
                content: PaneContent::Workbench,
                graph_id: GraphId::from_uuid(uuid::Uuid::from_u128(1)),
            },
        };
        layout.summon_leaf(
            &[],
            InsertSide::Right,
            PaneNode::Leaf {
                pane_id: PaneId(1),
                content: PaneContent::Roster,
                graph_id: GraphId::from_uuid(uuid::Uuid::from_u128(1)),
            },
        );
        layout.set_split_ratio(&[], 0.66);
        layout
    }

    #[test]
    fn save_then_load_round_trips_layout() {
        let dir = temp_session_dir("round-trip");
        let original = sample_layout();
        save_frisket_layout(&dir, &original).unwrap();
        let restored = load_frisket_layout(&dir)
            .unwrap()
            .expect("frame file present");
        assert_eq!(restored, original);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_returns_none_when_no_file() {
        let dir = temp_session_dir("no-file");
        assert!(load_frisket_layout(&dir).unwrap().is_none());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn malformed_json_is_invalid_data() {
        let dir = temp_session_dir("malformed");
        fs::write(frame_layout_path(&dir), "{ not json").unwrap();
        match load_frisket_layout(&dir) {
            Err(e) => assert_eq!(e.kind(), io::ErrorKind::InvalidData),
            Ok(_) => panic!("expected malformed JSON to fail"),
        }
        fs::remove_dir_all(&dir).ok();
    }
    #[test]
    fn panes_retired_before_version_2_are_not_read() {
        for tag in ["Steward", "Apparatus"] {
            assert!(serde_json::from_value::<PaneContent>(tag.into()).is_err());
        }
        // A kind no build registers stays itself; it is not turned into another pane.
        for kind in ["turnstone.steward", "turnstone.apparatus"] {
            let saved = serde_json::json!({ "Registered": kind });
            let content: PaneContent = serde_json::from_value(saved).unwrap();
            assert_eq!(content.kind_id().as_str(), kind);
        }
    }
    #[test]
    fn two_saved_overviews_in_one_space_both_load() {
        let dir = temp_session_dir("two-overviews");
        let mut layout = sample_layout();
        let gloss = |sections: &[&str]| {
            PaneContent::Gloss(super::super::PaneComposition {
                sections: sections.iter().map(|id| id.to_string()).collect(),
                in_drawer: false,
            })
        };
        *layout.content_mut(PaneId(1)).unwrap() = gloss(&["recent"]);
        layout.summon_leaf(
            &[],
            InsertSide::Right,
            PaneNode::Leaf {
                pane_id: PaneId(2),
                content: gloss(&["downloads"]),
                graph_id: GraphId::from_uuid(uuid::Uuid::from_u128(1)),
            },
        );
        save_frisket_layout(&dir, &layout).unwrap();
        let loaded = load_frisket_layout(&dir).unwrap().unwrap();
        let overviews = loaded
            .iter_leaves()
            .filter(|(_, content, _)| matches!(content, PaneContent::Gloss(_)))
            .count();
        assert_eq!(overviews, 2, "a saved layout keeps both Overviews");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn configured_gloss_section_order_survives_frame_and_lens_save() {
        let dir = temp_session_dir("gloss-order");
        let mut layout = sample_layout();
        *layout.content_mut(PaneId(1)).unwrap() =
            PaneContent::Gloss(super::super::PaneComposition {
                sections: vec!["recent".into(), "downloads".into(), "removed".into()],
                in_drawer: true,
            });
        save_frisket_layout(&dir, &layout).unwrap();
        save_lens_spaces(&dir, &[Some(layout.clone())]).unwrap();
        assert_eq!(load_frisket_layout(&dir).unwrap(), Some(layout.clone()));
        assert_eq!(load_lens_spaces(&dir).unwrap(), Some(vec![Some(layout)]));
        fs::remove_dir_all(dir).unwrap();
    }
}
