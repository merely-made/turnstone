use super::*;

impl GraphRuntime {
    pub(crate) fn origin(&self) -> Option<crate::host_journal::RuntimeOrigin> {
        self.origin
    }

    pub(crate) fn scene_at_rest(&self) -> bool {
        self.scene_transition.is_none() && !self.canvas.has_stop_return()
    }

    pub fn new(graph: GraphId, session: Option<SessionId>, mut canvas: Canvas) -> Self {
        canvas.set_graph_grammar(true);
        Self {
            instance: uuid::Uuid::new_v4(),
            graph,
            session,
            canvas,
            scene_transition: None,
            physics_status: None,
            scene_save_pending: false,
            scene_restore_pending: false,
            view: Default::default(),
            settled: None,
            subgraphs: Default::default(),
            origin: None,
            persistence: crate::session_persistence::SessionPersistence::Unbound,
        }
    }
}
