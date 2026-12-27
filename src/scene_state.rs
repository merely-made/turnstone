use std::io;
use std::path::Path;

use cartography::canvas::Canvas;
use cartography::canvas::physics_controls::FREE_ARRANGEMENT;
use cartography::canvas::saved_scene::{self, SceneReadError};
use graphshell_host::live_view::{
    LIVE_VIEW_RECORD_VERSION, LiveViewCursor, LiveViewRecord, LiveViewSource,
};
use incipit::view::ViewIntent;
use pandect::{NodeFacetStore, SavedSceneV3};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::panes::GraphId;

const VIEW_PROVIDER: &str = "turnstone.graph";

fn live_source(graph: GraphId) -> LiveViewSource {
    LiveViewSource {
        provider: VIEW_PROVIDER.to_owned(),
        scope: scope(graph),
        cursor: LiveViewCursor::Live,
    }
}

const OLD_FOLDS_FILE: &str = "folds.json";
const WORKING_SCENE: &str = "Turnstone working scene";

pub(crate) fn scope(graph: GraphId) -> String {
    format!("turnstone:graph:{}", graph.as_uuid())
}

#[derive(Default)]
pub(crate) struct ViewState {
    pub(crate) read_only: bool,
    pub(crate) unavailable_source: Option<LiveViewSource>,
    scene_refused: bool,
    retained: Vec<Value>,
    // Local placement only. Opaque revision keys keep selector text out of this record.
    pub(crate) document_arrangements:
        std::collections::BTreeMap<String, cartography::document_map::Arrangement>,
}

impl ViewState {
    pub(crate) fn refuse_scene(&mut self) {
        self.scene_refused = true;
    }

    #[cfg(test)]
    pub(crate) fn retained_len(&self) -> usize {
        self.retained.len()
    }
}

const OLD_KEYS: [&str; 8] = [
    "layout_strategy",
    "physics_law",
    "physics_paused",
    "physics_overlays",
    "physics_kind_source",
    "physics_mass_source",
    "physics_depth_source",
    "command_menu",
];

pub(crate) fn refuse_old_files(dir: &Path) -> Result<(), String> {
    let path = crate::session::view_intent_path(dir);
    if let Ok(Some(object)) = read_object(&path)
        && OLD_KEYS.iter().any(|key| object.contains_key(*key))
    {
        return Err(crate::old_form::refusal(&path, "a flat view intent"));
    }
    let folds = dir.join(OLD_FOLDS_FILE);
    if folds.symlink_metadata().is_ok() {
        return Err(crate::old_form::refusal(
            &folds,
            "folds outside the view intent",
        ));
    }
    Ok(())
}

pub(crate) fn refuse_old_facets(
    dir: &Path,
    facets: &NodeFacetStore,
    container: Option<Uuid>,
) -> Result<(), String> {
    let saved =
        container.is_some_and(|id| cartography::saved_scene::stored_scene(facets, id).is_some());
    let old = container.is_some_and(|id| cartography::scene_facets::has_scene_facets(facets, id))
        || !cartography::arrangement_facets::read_arrangement_geometry(facets, container)
            .is_empty();
    if old && !saved {
        return Err(crate::old_form::refusal(
            &pandect::node_facets_path(dir),
            "an arrangement outside a saved scene",
        ));
    }
    Ok(())
}

pub(crate) struct OpenedView {
    pub(crate) state: ViewState,
    pub(crate) commands: cambium::CommandChoices,
}

pub(crate) fn open_view(dir: &Path, graph: GraphId, canvas: &mut Canvas) -> OpenedView {
    canvas.restore_folds(vec![]);
    let mut opened = OpenedView {
        state: ViewState::default(),
        commands: Default::default(),
    };
    let path = crate::session::view_intent_path(dir);
    let mut raw_folds: Vec<Value> = Vec::new();
    match read_object(&path) {
        Ok(None) => {},
        Ok(Some(mut object)) => {
            if object.contains_key("source") || object.contains_key("view") {
                if let Some(value) = object.remove("document_arrangements_v1") {
                    match serde_json::from_value(value) {
                        Ok(saved) => opened.state.document_arrangements = saved,
                        Err(_) => {
                            opened.state.read_only = true;
                            return opened;
                        },
                    }
                }
                let record = serde_json::from_value::<LiveViewRecord>(Value::Object(object));
                match record {
                    Ok(record)
                        if record.validate().is_ok() && record.source == live_source(graph) =>
                    {
                        opened.commands = record.view.commands.unwrap_or_default();
                        opened.state.retained = record.view.retained_folds;
                        let missing = canvas.restore_folds(record.view.folds);
                        opened
                            .state
                            .retained
                            .extend(missing.into_iter().map(|fold| json!(fold)));
                    },
                    Ok(record) => {
                        tracing::warn!(source = ?record.source, path = ?path, "saved view cannot be resolved against this graph");
                        opened.state.unavailable_source = Some(record.source);
                        opened.state.read_only = true;
                    },
                    Err(error) => {
                        tracing::warn!(%error, path = ?path, "invalid saved view preserved unread");
                        opened.state.read_only = true;
                    },
                }
                return opened;
            }
            if let Some(Value::Array(records)) = object.remove("folds") {
                raw_folds.extend(records);
            }
            if let Some(Value::Array(records)) = object.remove("retained_folds") {
                opened.state.retained.extend(records);
            }
            match serde_json::from_value::<ViewIntent>(Value::Object(object)) {
                Ok(read) => opened.commands = read.commands.unwrap_or_default(),
                Err(error) => {
                    tracing::warn!(%error, path = ?path, "failed to parse view intent");
                    opened.state.read_only = true;
                },
            }
        },
        Err(error) => {
            tracing::warn!(%error, path = ?path, "view intent preserved unread");
            opened.state.read_only = true;
        },
    }
    let mut records = Vec::new();
    for raw in raw_folds {
        match serde_json::from_value::<incipit::curation::FoldRecord>(raw.clone()) {
            Ok(record) if record.source_scope == scope(graph) && record.validate().is_ok() => {
                records.push(record)
            },
            _ => opened.state.retained.push(raw),
        }
    }
    opened.state.retained.extend(
        canvas
            .restore_folds(records)
            .into_iter()
            .map(|record| json!(record)),
    );
    if !opened.state.retained.is_empty() {
        tracing::warn!(
            count = opened.state.retained.len(),
            "saved folds refused; records retained intact"
        );
    }
    opened
}

fn read_object(path: &Path) -> io::Result<Option<serde_json::Map<String, Value>>> {
    if !crate::session_persistence::require_complete_file(path)? {
        return Ok(None);
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(object)) => Ok(Some(object)),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "not an object")),
        Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
    }
}

pub(crate) fn save_view(
    dir: &Path,
    graph: GraphId,
    canvas: &Canvas,
    commands: &cambium::CommandChoices,
    state: &ViewState,
) -> Result<(), String> {
    if state.read_only {
        return Err("unreadable view intent preserved".into());
    }
    let intent = ViewIntent {
        folds: canvas.fold_records().to_vec(),
        retained_folds: state.retained.clone(),
        commands: (commands != &cambium::CommandChoices::default()).then(|| commands.clone()),
        ..ViewIntent::default()
    };
    let record = LiveViewRecord {
        version: LIVE_VIEW_RECORD_VERSION,
        source: live_source(graph),
        view: intent,
    };
    record.validate().map_err(|error| error.to_string())?;
    let mut record = serde_json::to_value(&record).map_err(|e| e.to_string())?;
    if !state.document_arrangements.is_empty() {
        record["document_arrangements_v1"] =
            serde_json::to_value(&state.document_arrangements).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(&record).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let target = crate::session::view_intent_path(dir);
    let tmp = target.with_extension("json.tmp");
    let result = (|| -> io::Result<()> {
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &target)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(error.to_string());
    }
    Ok(())
}

pub(crate) fn stage_scene(canvas: &mut Canvas, container: Uuid, state: &ViewState) {
    stage_scene_since(canvas, container, state, None);
}

/// Kept with the settled graph, never written as a second scene record.
pub(crate) struct StagedScene {
    container: Uuid,
    scene: SavedSceneV3,
}

impl StagedScene {
    fn matches(&self, held: &NodeFacetStore, current: &NodeFacetStore) -> bool {
        // The persistent store shares the exact facet row until any edit.
        // Holding both snapshots makes pointer reuse after removal impossible.
        held.facets_of(&self.container)
            .zip(current.facets_of(&self.container))
            .is_some_and(|(a, b)| std::ptr::eq(a, b))
    }
}

pub(crate) fn stage_scene_since(
    canvas: &mut Canvas,
    container: Uuid,
    state: &ViewState,
    previous: Option<(&StagedScene, &NodeFacetStore)>,
) -> Option<StagedScene> {
    if state.scene_refused {
        return None;
    }
    let arrangement = canvas
        .layout_strategy()
        .unwrap_or(FREE_ARRANGEMENT)
        .to_owned();
    match canvas.capture_scene(WORKING_SCENE, &arrangement, "") {
        Ok(scene) => {
            // Always capture the live geometry and selection. A title edit
            // alone need not serialize or journal thousands of positions.
            if let Some((last, held)) = previous
                && container == last.container
                && scene == last.scene
                && last.matches(held, canvas.facets())
            {
                return Some(StagedScene { container, scene });
            }
            if let Err(error) = crate::graph_facets::edit_canvas_facets(canvas, |facets| {
                cartography::saved_scene::write_saved_scene(facets, container, &scene)
            }) {
                tracing::warn!(%error, "saved scene facet edit was refused");
                return None;
            }
            Some(StagedScene { container, scene })
        },
        Err(error) => {
            tracing::warn!(%error, "scene capture refused; the saved scene is unchanged");
            None
        },
    }
}

pub(crate) fn read_scene(
    facets: &NodeFacetStore,
    container: Uuid,
) -> Option<Result<SavedSceneV3, SceneReadError>> {
    cartography::saved_scene::stored_scene(facets, container).map(saved_scene::read_scene)
}
