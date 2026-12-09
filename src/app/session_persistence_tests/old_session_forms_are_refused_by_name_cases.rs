// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::observe::AppEvent;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// A session this build saved, with one page in it and no app holding it.
struct Saved {
    root: tempfile::TempDir,
    id: crate::panes::SessionId,
    dir: PathBuf,
    node: Uuid,
}

fn opened(effects: &[Effect]) -> crate::panes::SessionId {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::SwitchSession { id } => Some(*id),
            _ => None,
        })
        .unwrap()
}

impl Saved {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut app = App::test_stub_at(root.path().to_path_buf());
        app.sessions = session::load_manifests(root.path());
        let id = opened(&app.update(Action::NewSession));
        app.adopt_session(id);
        let key = app.graph_runtimes.visit("https://old-form.test/page");
        let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
        app.persist_session_graph().unwrap();
        let dir = app.session_dir();
        Self {
            root,
            id,
            dir,
            node,
        }
    }

    /// A later run over the same root.
    fn reopen(&self) -> App {
        let mut app = App::test_stub_at(self.root.path().to_path_buf());
        app.sessions = session::load_manifests(self.root.path());
        app.take_events();
        app.adopt_session(self.id);
        app
    }

    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file() && path.extension().is_none_or(|e| e != "lock"))
            .map(|path| (path.clone(), std::fs::read(&path).unwrap()))
            .collect()
    }

    /// The session is refused by `file`'s name, nothing in its folder moves,
    /// and a new session still starts beside it.
    fn assert_refused(&self, file: &Path, form: &str) {
        let before = self.files();
        let mut app = self.reopen();
        assert!(app.session_load_refused(), "{form}: the session is refused");
        let error = app
            .take_events()
            .into_iter()
            .find_map(|event| match event {
                AppEvent::SessionLoadRefused { error } => Some(error),
                _ => None,
            })
            .expect("the refusal is an event");
        assert!(error.contains(&file.display().to_string()), "{error}");
        assert!(error.contains(form), "{error}");
        assert!(app.persist_session_graph().is_err());
        assert_eq!(self.files(), before, "{form}: refused, not rewritten");
        let fresh = opened(&app.update(Action::NewSession));
        app.adopt_session(fresh);
        assert!(!app.session_load_refused(), "a new session starts");
        app.persist_session_graph().unwrap();
        assert_eq!(self.files(), before, "{form}: the old session stays");
    }

    fn assert_opens(&self) {
        let app = self.reopen();
        assert!(!app.session_load_refused());
        assert!(
            app.graph_runtimes
                .graph()
                .get_node_by_id(self.node)
                .is_some()
        );
    }

    /// Edit the saved graph as written, for columns only an old build wrote.
    fn edit_graph(&self, edit: impl FnOnce(&mut serde_json::Value)) -> PathBuf {
        let path = self.dir.join(pandect::session_graph_store::GRAPH_FILE);
        let mut wire = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        edit(&mut wire);
        std::fs::write(&path, serde_json::to_vec(&wire).unwrap()).unwrap();
        path
    }

    fn edit_facets(&self, edit: impl FnOnce(&mut pandect::NodeFacetStore)) -> PathBuf {
        let mut facets = pandect::load_node_facets(&self.dir).unwrap().unwrap();
        edit(&mut facets);
        pandect::save_node_facets(&self.dir, &facets).unwrap();
        pandect::node_facets_path(&self.dir)
    }
}

#[test]
fn a_session_this_build_saved_opens() {
    Saved::new().assert_opens();
}

/// The engine is gone, so the page fails by name; the choice is not changed.
#[test]
fn a_saved_genet_web_viewer_is_kept_as_saved() {
    let engine = inker::routing::ENGINE_GENET_WEB;
    let saved = Saved::new();
    saved.edit_facets(|facets| {
        let mut states = crate::session::browser_node_state::BrowserNodeStates::new();
        states.entry(saved.node).viewer_override = Some(engine.into());
        crate::session::web_facets::write_web_states(facets, &states);
    });
    let app = saved.reopen();
    assert!(!app.session_load_refused());
    assert_eq!(
        app.browser
            .get(saved.node)
            .unwrap()
            .viewer_override
            .as_deref(),
        Some(engine)
    );
    let error = crate::shell::standard_content_engines()
        .spawn(
            engine,
            &inker::SessionSpawnRequest::new("https://old-form.test/page"),
        )
        .err()
        .expect("no engine answers to it")
        .to_string();
    assert!(error.contains(engine), "{error}");
}

#[test]
fn node_metadata_columns_are_refused() {
    let saved = Saved::new();
    let graph = saved.edit_graph(|wire| wire["nodes"][0]["is_pinned"] = true.into());
    saved.assert_refused(&graph, "node metadata columns");
}

#[test]
fn images_inside_the_graph_are_refused() {
    let saved = Saved::new();
    let graph = saved.edit_graph(|wire| {
        let png = session::encode_rgba_png(&[1, 2, 3, 255], 1, 1).unwrap();
        wire["nodes"][0]["thumbnail_png"] = serde_json::json!(png);
    });
    saved.assert_refused(&graph, "images inside the graph");
    assert!(!saved.dir.join("images").exists());
}

#[test]
fn browser_state_inside_the_graph_is_refused() {
    let saved = Saved::new();
    let graph = saved.edit_graph(|wire| {
        wire["nodes"][0]["session_state"]["scroll_x"] = 20.0.into();
    });
    saved.assert_refused(&graph, "browser state inside the graph");
}

#[test]
fn browser_state_outside_the_facets_is_refused() {
    let saved = Saved::new();
    let old = saved.dir.join("browser_nodes.json");
    let state = serde_json::json!({"nodes": {(saved.node.to_string()): {"scroll": [0.0, 5.0]}}});
    std::fs::write(&old, state.to_string()).unwrap();
    saved.assert_refused(&old, "browser state outside facets.json");
    // An old build kept the file beside the facets that took its state.
    saved.edit_facets(|facets| {
        let mut states = crate::session::browser_node_state::BrowserNodeStates::new();
        states.entry(saved.node).scroll = Some((0.0, 5.0));
        crate::session::web_facets::write_web_states(facets, &states);
    });
    saved.assert_opens();
}

#[test]
fn controls_saved_as_node_tags_are_refused() {
    let saved = Saved::new();
    let graph = saved.edit_graph(|wire| wire["nodes"][0]["tags"] = serde_json::json!(["keep"]));
    saved.assert_refused(&graph, "keep, feed, feed-entry or unread as a node tag");
}

/// The same word as a person's tag lands on the page, not in the old column.
#[test]
fn a_tag_named_keep_is_not_the_old_form() {
    let saved = Saved::new();
    let mut app = saved.reopen();
    assert!(app.graph_runtimes.tag_node(saved.node, "keep"));
    app.persist_session_graph().unwrap();
    drop(app);
    saved.assert_opens();
}

#[test]
fn a_participant_binding_that_names_its_own_world_is_refused() {
    let saved = Saved::new();
    let facets = saved.edit_facets(|facets| {
        facets
            .set(
                saved.node,
                periplus::FacetId::new(crate::denizen::denizen_facets::DENIZEN_BINDING),
                serde_json::json!({"subject": "aa".repeat(32), "nested_log": "trail-keeper"}),
                &periplus::AcceptAll,
            )
            .unwrap();
    });
    saved.assert_refused(&facets, "a participant binding that names its own world");
}

#[test]
fn a_session_without_a_graph_id_is_refused() {
    let saved = Saved::new();
    let manifest = saved.dir.join(session::manifest_store::MANIFEST_FILE);
    let mut wire: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    wire["root_graph_id"] = serde_json::json!(Uuid::nil());
    std::fs::write(&manifest, wire.to_string()).unwrap();
    saved.assert_refused(&manifest, "a session without a graph id");
}

#[test]
fn facets_keyed_by_a_nil_graph_id_are_refused() {
    let saved = Saved::new();
    let facets = saved.edit_facets(|facets| {
        facets
            .set(
                Uuid::nil(),
                periplus::FacetId::new("scene.damping"),
                serde_json::json!(0.5),
                &periplus::AcceptAll,
            )
            .unwrap();
    });
    saved.assert_refused(&facets, "facets keyed by a nil graph id");
}

#[test]
fn pane_files_before_the_workspace_file_are_refused() {
    for (current, old, text) in [
        ("workspace.json", "frame.json", "{}"),
        ("window-workspaces.json", "windows.json", "[]"),
    ] {
        let saved = Saved::new();
        let _ = std::fs::remove_file(saved.dir.join(current));
        let old = saved.dir.join(old);
        std::fs::write(&old, text).unwrap();
        saved.assert_refused(&old, "panes before the workspace file");
    }
}

/// An old build left these beside the files that took their place.
#[test]
fn old_pane_files_beside_current_ones_are_spent() {
    let saved = Saved::new();
    let app = saved.reopen();
    session::save_frisket_layout(&saved.dir, &app.frisket);
    session::save_lens_spaces(&saved.dir, &app.lenses);
    drop(app);
    for name in ["frame.json", "windows.json"] {
        std::fs::write(saved.dir.join(name), "{}").unwrap();
    }
    saved.assert_opens();
}

#[test]
fn a_version_1_pane_workspace_is_refused() {
    for name in ["workspace.json", "window-workspaces.json"] {
        let saved = Saved::new();
        let path = saved.dir.join(name);
        std::fs::write(&path, r#"{"version":1,"layout":[]}"#).unwrap();
        saved.assert_refused(&path, "a pane workspace before version 2");
    }
}

#[test]
fn a_flat_view_intent_is_refused() {
    let saved = Saved::new();
    let view = session::view_intent_path(&saved.dir);
    std::fs::write(
        &view,
        r#"{"layout_strategy":"grid.default","physics_paused":true}"#,
    )
    .unwrap();
    saved.assert_refused(&view, "a flat view intent");
}

#[test]
fn folds_outside_the_view_intent_are_refused() {
    let saved = Saved::new();
    let folds = saved.dir.join("folds.json");
    std::fs::write(&folds, r#"{"version":1,"records":[]}"#).unwrap();
    saved.assert_refused(&folds, "folds outside the view intent");
}

#[test]
fn an_arrangement_outside_a_saved_scene_is_refused() {
    let saved = Saved::new();
    let container = saved.reopen().container_id().unwrap();
    let form = "an arrangement outside a saved scene";
    let place = |facets: &mut pandect::NodeFacetStore| {
        cartography::arrangement_facets::write_arrangement_positions(
            facets,
            [(saved.node, (4.0, 5.0))],
        );
    };
    // Beside a saved scene the old facets are spent.
    saved.edit_facets(place);
    saved.assert_opens();
    let facets = saved.edit_facets(|facets| {
        facets.remove_node(&container);
        place(facets);
    });
    saved.assert_refused(&facets, form);
    let facets = saved.edit_facets(|facets| {
        *facets = pandect::NodeFacetStore::new();
        cartography::scene_facets::write_scene_facets(
            facets,
            container,
            &cartography::scene_facets::SceneFacets {
                physics_damping: 5.5,
                ..Default::default()
            },
        );
    });
    saved.assert_refused(&facets, form);
}

/// The reading file refuses on its own: the session opens, and nothing saves over it.
#[test]
fn a_scope_bookmark_that_is_only_its_anchor_is_refused() {
    use crate::scope_navigation::{ScopeBookmark, ScopeLevel, ScopePlace};
    fn bare(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                if let Some(anchor) = fields.get_mut("anchor")
                    && anchor.get("reading").is_some()
                {
                    *anchor = anchor["reading"].take();
                }
                fields.values_mut().for_each(bare);
            },
            serde_json::Value::Array(items) => items.iter_mut().for_each(bare),
            _ => {},
        }
    }
    let saved = Saved::new();
    let mut reading = crate::reading_view::ReadingState::default();
    let anchor = tabard::ReadingAnchor {
        source: "https://old-form.test/page".into(),
        revision: 1,
        text: 3,
        offset: 0,
        exact: "A retained passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 300.0,
    };
    reading
        .scope
        .navigation
        .visit(cambium::scope_navigation::ScopeVisit {
            place: ScopePlace {
                level: ScopeLevel::Document,
                graph: crate::panes::GraphId::from_uuid(Uuid::from_u128(7)),
                root: Some(saved.node),
                focus: Some(saved.node),
                contexts: None,
            },
            camera: None,
            anchor: Some(ScopeBookmark {
                reading: Some(anchor),
                ..Default::default()
            }),
        });
    reading.save(&saved.dir).unwrap();
    // The bookmark as this build writes it opens.
    assert_eq!(saved.reopen().reading.load_error, None);
    let path = saved.dir.join("reading-projections.json");
    let mut wire = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    bare(&mut wire);
    std::fs::write(&path, serde_json::to_vec(&wire).unwrap()).unwrap();
    let before = saved.files();
    let app = saved.reopen();
    assert!(!app.session_load_refused());
    let error = app.reading.load_error.clone().expect("refused");
    assert!(error.contains(&path.display().to_string()), "{error}");
    assert!(
        error.contains("a scope bookmark that is only its anchor"),
        "{error}"
    );
    assert!(app.reading.save(&app.session_dir()).is_err());
    assert_eq!(saved.files()[&path], before[&path], "left as it is");
}
