// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Native scene state, held as Graphshell holds it. The canvas's saved scene
//! (`Canvas::capture_scene`: dynamics spec, selection, camera, pause and the
//! cartography geometry) rides one `graphshell.saved-scene/v4` facet on the
//! graph's container node in `facets.json`; the rest of the view (folds, the
//! command menu) is an `incipit::view::ViewIntent` in `view-intent.json`. A session
//! saved before this (`arrangement.*` and `scene.*` facets, a flat
//! `view-intent.json`, `folds.json`) is refused by name.

use std::io;
use std::path::Path;

use cartography::canvas::physics_controls::FREE_ARRANGEMENT;
use cartography::canvas::saved_scene::{self, SceneReadError};
use cartography::canvas::Canvas;
use incipit::view::ViewIntent;
use pandect::{NodeFacetStore, SavedSceneV3};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::GraphRuntimePool;
use crate::panes::GraphId;

/// The fold sidecar the view intent replaced.
const OLD_FOLDS_FILE: &str = "folds.json";
const WORKING_SCENE: &str = "Turnstone working scene";

pub(crate) fn scope(graph: GraphId) -> String {
    format!("turnstone:graph:{}", graph.as_uuid())
}

/// What a runtime holds about the files its view reads and writes.
#[derive(Default)]
pub(crate) struct ViewState {
    /// An unreadable or interrupted view-intent file: saves leave its bytes
    /// intact.
    pub(crate) read_only: bool,
    /// The saved scene this build refused to read: the next save leaves the
    /// facet alone rather than replacing what a newer host wrote.
    scene_refused: bool,
    /// Fold records the canvas did not take (another scope, a newer version,
    /// a member since gone), kept as written.
    retained: Vec<Value>,
}

impl ViewState {
    #[cfg(test)]
    pub(crate) fn retained_len(&self) -> usize {
        self.retained.len()
    }
}

/// Top-level keys only the flat view intent had.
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

/// Refuses the view files in the forms before the view intent.
pub(crate) fn refuse_old_files(dir: &Path) -> Result<(), String> {
    let path = crate::session::view_intent_path(dir);
    // An unreadable view intent is `open_view`'s to preserve.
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

/// Refuses arrangement or scene facets that no saved scene replaced.
pub(crate) fn refuse_old_facets(
    dir: &Path,
    facets: &NodeFacetStore,
    container: Option<Uuid>,
) -> Result<(), String> {
    let saved = container
        .is_some_and(|id| cartography::saved_scene::stored_scene(facets, id).is_some());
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

/// What opening a session's view found.
pub(crate) struct OpenedView {
    pub(crate) state: ViewState,
    pub(crate) commands: cambium::CommandChoices,
}

/// Read the view-intent file, restoring the canvas's folds. A missing or
/// malformed file never prevents the session from opening.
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
            if let Some(Value::Array(records)) = object.remove("folds") {
                raw_folds.extend(records);
            }
            // Kept as written, never taken up again on a later open.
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

/// A JSON object read from `path`: `None` when absent, an error when it is
/// interrupted, unreadable or not an object.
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

/// Write the view intent: the canvas's folds, the records it could not take
/// and the command menu. Built whole from the live state, so every save is
/// the same save.
pub(crate) fn save_view(
    dir: &Path,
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
    let bytes = serde_json::to_vec_pretty(&intent).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let target = crate::session::view_intent_path(dir);
    let tmp = target.with_extension("json.tmp");
    let result = (|| -> io::Result<()> {
        std::fs::write(&tmp, &bytes)?;
        if target.exists() {
            std::fs::remove_file(&target)?;
        }
        std::fs::rename(&tmp, &target)
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(error.to_string());
    }
    Ok(())
}

/// Capture `canvas` as its graph's saved scene, on `container`. A scene this
/// build refused to read is left as it was written.
pub(crate) fn stage_scene(canvas: &mut Canvas, container: Uuid, state: &ViewState) {
    if state.scene_refused {
        return;
    }
    let arrangement = canvas
        .layout_strategy()
        .unwrap_or(FREE_ARRANGEMENT)
        .to_owned();
    match canvas.capture_scene(WORKING_SCENE, &arrangement, "") {
        Ok(scene) => {
            if let Err(error) = crate::graph_facets::edit_canvas_facets(canvas, |facets| {
                cartography::saved_scene::write_saved_scene(facets, container, &scene)
            }) {
                tracing::warn!(%error, "saved scene facet edit was refused");
            }
        },
        Err(error) => tracing::warn!(%error, "scene capture refused; the saved scene is unchanged"),
    }
}

/// The saved scene on `container`, if there is one.
pub(crate) fn read_scene(
    facets: &NodeFacetStore,
    container: Uuid,
) -> Option<Result<SavedSceneV3, SceneReadError>> {
    cartography::saved_scene::stored_scene(facets, container).map(saved_scene::read_scene)
}

/// What restoring a scene did.
pub(crate) struct Restored {
    /// Positions came from a saved scene, for the first frame to adopt.
    pub(crate) positions: bool,
    /// Whether the scene saved physics paused; `None` with no scene.
    pub(crate) paused: Option<bool>,
}

/// Dress the active canvas (its graph already adopted) with the saved scene
/// on `container`. The host records the arrangement as computed on its first
/// frame.
pub(crate) fn restore_scene(
    pool: &mut GraphRuntimePool,
    container: Option<Uuid>,
    opened: &mut OpenedView,
) -> Restored {
    let none = Restored {
        positions: false,
        paused: None,
    };
    let scene = match container.and_then(|c| read_scene(pool.facets(), c)) {
        Some(Ok(scene)) => Some(scene),
        Some(Err(error)) => {
            tracing::warn!(
                ?error,
                "saved scene refused; the session opens on its defaults"
            );
            opened.state.scene_refused = true;
            None
        },
        None => None,
    };
    let Some(scene) = scene else {
        return none;
    };
    if let Err(error) = pool.apply_scene(&scene, None) {
        tracing::warn!(%error, "saved scene refused; the session opens on its defaults");
        opened.state.scene_refused = true;
        return none;
    }
    Restored {
        positions: !scene.cartography.is_empty(),
        paused: Some(scene.physics_paused),
    }
}
