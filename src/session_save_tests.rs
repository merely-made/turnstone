use super::*;
use crate::action::Effect;
use crate::app::App;
use crate::panes::{GraphId, SessionId};
use kernel::types::ImageRef;

impl App {
    pub(crate) fn persist_session_graph(&mut self) -> io::Result<()> {
        self.prepare_session_save()?.write().map(drop)
    }

    pub(crate) fn persist_owned_graph(&self) -> io::Result<()> {
        let owner = self.graph_runtimes.active_persistence();
        owner.save_graph(&self.session_dir(), self.graph_runtimes.graph())
    }

    pub(crate) fn persist_bound_graph_snapshot(
        &self,
        graph: GraphId,
        runtime: uuid::Uuid,
        session: SessionId,
    ) -> io::Result<()> {
        self.prepare_graph_snapshot(graph, runtime, session)?
            .write()
            .map(drop)
    }

    pub(crate) fn persist_graph_scene(&mut self, graph: GraphId) -> io::Result<()> {
        if let Some(runtime) = self.graph_runtimes.get_mut(graph) {
            runtime.scene_save_pending = true;
        }
        if let Some(save) = self.prepare_scene_save(graph, true)? {
            save.write()?;
        }
        self.save_scene_view(graph)
    }
}

fn saved_facets(app: &App) -> NodeFacetStore {
    pandect::load_node_facets(&app.session_dir())
        .unwrap()
        .unwrap()
}

#[test]
fn a_prepared_save_writes_the_graph_as_it_was_and_names_unused_images() {
    let mut app = App::test_stub();
    let page = app.graph_runtimes.visit("https://one.test/");
    let id = app.graph_runtimes.graph().get_node(page).unwrap().id;
    let (used, unused) = (
        ImageRef::new([1; 32], 1, 1),
        ImageRef::new([2; 32], 1, 1),
    );
    assert!(app.graph_runtimes.set_node_favicon_for(id, used));
    let directory = app.session_dir();
    for image in [used, unused] {
        crate::session::save_image_blob(&directory, &image.hex(), b"image");
    }
    let save = app.prepare_session_save().unwrap();
    app.graph_runtimes.visit("https://later.test/");
    assert_eq!(save.write().unwrap(), [unused.hex()]);
    let file = directory.join(pandect::session_graph_store::GRAPH_FILE);
    let saved = crate::session_graph_file::load(&file).unwrap().unwrap();
    let pages: Vec<_> = saved.nodes().map(|(_, page)| page.url()).collect();
    assert!(pages.contains(&"https://one.test/"));
    assert!(!pages.contains(&"https://later.test/"));
}

#[test]
fn a_scene_save_waits_for_rest_unless_told_to_run_and_leaves_the_graph_file_alone() {
    let mut app = App::test_stub();
    app.graph_runtimes.visit("https://one.test/");
    app.persist_session_graph().unwrap();
    let graph = app.graph_runtimes.active_graph();
    let file = app
        .session_dir()
        .join(pandect::session_graph_store::GRAPH_FILE);
    let before = std::fs::read(&file).unwrap();
    assert!(app.prepare_scene_save(graph, true).unwrap().is_none());

    app.graph_runtimes.visit("https://two.test/");
    let runtime = app.graph_runtimes.get_mut(graph).unwrap();
    runtime.scene_save_pending = true;
    assert!(runtime.scene_at_rest());
    let save = app.prepare_scene_save(graph, false).unwrap().unwrap();
    assert!(!app.graph_runtimes.get(graph).unwrap().scene_save_pending);
    assert!(save.write().unwrap().is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert_eq!(&saved_facets(&app), app.graph_runtimes.graph().facets());
}

#[test]
fn a_snapshot_of_a_graph_that_changed_owner_is_refused() {
    let mut app = App::test_stub();
    app.persist_session_graph().unwrap();
    let graph = app.graph_runtimes.active_graph();
    let Some(Effect::SaveSession) = app.graph_snapshot_save_effect(graph) else {
        panic!("the active graph is saved with its session");
    };
    let runtime = app.graph_runtimes.get(graph).unwrap().instance;
    let session = app.session_id;
    assert!(
        app.prepare_graph_snapshot(graph, uuid::Uuid::new_v4(), session)
            .is_err()
    );
    app.prepare_graph_snapshot(graph, runtime, session)
        .unwrap()
        .write()
        .unwrap();
}
