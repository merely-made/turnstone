#[cfg(test)]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::panes::FrisketLayout;

pub const FRAME_FILE: &str = "workspace.json";
const OLD_FRAME_FILE: &str = "frame.json";
pub const WINDOWS_FILE: &str = "window-workspaces.json";
const OLD_WINDOWS_FILE: &str = "windows.json";

use super::workspace_store::{invalid, load, refuse_old_form, write};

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
    save_primary(session_dir, layout, None, None, None)
}
pub(crate) fn save_primary(
    session_dir: &Path,
    layout: &FrisketLayout,
    current: Option<super::PaneId>,
    next: Option<u64>,
    publisher: Option<super::PaneId>,
) -> io::Result<()> {
    let record = super::WorkspaceRecord::capture(layout.clone(), current, next)
        .map_err(invalid)?
        .with_publisher(publisher);
    super::workspace_store::write_record(&frame_layout_path(session_dir), &record)
}
pub(crate) fn load_primary(session_dir: &Path) -> io::Result<Option<super::WorkspaceRecord>> {
    let text = match std::fs::read_to_string(frame_layout_path(session_dir)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let record = super::WorkspaceRecord::decode(serde_json::from_str(&text).map_err(invalid)?)
        .map_err(invalid)?;
    Ok(Some(record))
}
pub fn load_frisket_layout(session_dir: &Path) -> io::Result<Option<FrisketLayout>> {
    Ok(load_primary(session_dir)?.map(|record| record.layout))
}
pub fn save_lens_spaces(session_dir: &Path, lenses: &[Option<FrisketLayout>]) -> io::Result<()> {
    let canonical: Vec<_> = lenses
        .iter()
        .map(|layout| layout.as_ref().map(canonical).transpose())
        .collect::<io::Result<_>>()?;
    write(&session_dir.join(WINDOWS_FILE), canonical)
}
pub fn load_lens_spaces(session_dir: &Path) -> io::Result<Option<Vec<Option<FrisketLayout>>>> {
    load(
        session_dir,
        WINDOWS_FILE,
        |lenses: Vec<Option<FrisketLayout>>| {
            lenses
                .iter()
                .map(|layout| layout.as_ref().map(canonical).transpose())
                .collect::<io::Result<Vec<_>>>()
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
    fn native_and_browser_records_exchange_the_layout_focus_and_identity_cursor() {
        let dir = tempfile::tempdir().unwrap();
        let graph = GraphId::new();
        let mut state = crate::panes::WorkspaceRecord::new(crate::panes::kind::GRAPH, graph);
        state.arrange_read(graph, true).unwrap();
        let path = frame_layout_path(dir.path());
        fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
        let native = load_primary(dir.path()).unwrap().unwrap();
        assert_eq!(state, native);
        save_primary(dir.path(), &native.layout, Some(PaneId(0)), Some(14), None).unwrap();
        let value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let result = crate::panes::WorkspaceRecord::restore(value, graph).unwrap();
        assert_eq!(result.current, PaneId(0));
        assert_eq!(result.next_identity(), 14);
        assert_eq!(result.layout, state.layout);
        let previous = serde_json::json!({"version":2,"layout":state.layout});
        fs::write(&path, serde_json::to_vec(&previous).unwrap()).unwrap();
        let old = load_primary(dir.path()).unwrap().unwrap();
        assert_eq!(old.next_identity(), 2);
        assert_eq!(old.layout, state.layout);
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
        for kind in ["turnstone.steward", "turnstone.apparatus"] {
            let saved = serde_json::json!({ "Registered": kind });
            let content: PaneContent = serde_json::from_value(saved).unwrap();
            assert_eq!(content.kind_id().as_str(), kind);
        }
    }
    #[test]
    fn configured_gloss_section_order_survives_frame_and_lens_save() {
        let dir = temp_session_dir("gloss-order");
        let mut layout = sample_layout();
        *layout.content_mut(PaneId(1)).unwrap() =
            PaneContent::Gloss(super::super::PaneComposition {
                sections: vec!["recent".into(), "downloads".into(), "removed".into()],
            });
        save_frisket_layout(&dir, &layout).unwrap();
        save_lens_spaces(&dir, &[Some(layout.clone())]).unwrap();
        assert_eq!(load_frisket_layout(&dir).unwrap(), Some(layout.clone()));
        assert_eq!(load_lens_spaces(&dir).unwrap(), Some(vec![Some(layout)]));
        fs::remove_dir_all(dir).unwrap();
    }
}
