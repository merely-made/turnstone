use super::*;
use crate::panes::kind;

struct Fixture {
    app: Application,
    graph: GraphId,
    frame: WorkspaceRecord,
    reading: Workbench,
    present: HashSet<Uuid>,
    editor: Editor,
    saved: Option<Value>,
}

impl Fixture {
    fn new() -> Self {
        let graph = GraphId::from_uuid(Uuid::from_u128(111));
        let mut frame = WorkspaceRecord::new(kind::GRAPH, graph);
        frame.show(kind::WORKBENCH, graph).unwrap();
        frame.show(kind::ROSTER, graph).unwrap();
        let mut reading = Workbench::new();
        reading.open_tile(Uuid::from_u128(1));
        assert!(reading.duplicate_view_as(Uuid::from_u128(1), Uuid::from_u128(2)));
        Self {
            app: Application::stock().unwrap(),
            graph,
            frame,
            reading,
            present: HashSet::from([Uuid::from_u128(1)]),
            editor: Editor::default(),
            saved: None,
        }
    }

    fn run(&mut self, command: Command) -> Result<Outcome, String> {
        self.editor.command(
            command,
            self.saved.as_ref(),
            Workspace {
                app: &self.app,
                graph: self.graph,
                frame: &self.frame,
                reading: &self.reading,
                present: &self.present,
                live_documents: None,
            },
        )
    }

    fn apply(&mut self) {
        let Outcome::Save(data) = self.run(Command::Apply).unwrap() else {
            panic!()
        };
        self.saved = Some(data);
        self.editor.finish_save(Ok(()));
    }
}

#[test]
fn saving_is_explicit_recoverable_and_excludes_closed_views_and_private_state() {
    let mut f = Fixture::new();
    let closed = Uuid::from_u128(3);
    assert!(f.reading.duplicate_view_as(Uuid::from_u128(1), closed));
    f.reading.close_tile(closed);
    let mut frame = f.frame.clone();
    frame
        .layout
        .workspace_mut()
        .unwrap()
        .view_states
        .insert(0, Value::from("private"));
    f.frame = frame;
    f.run(Command::Create("Study".into())).unwrap();
    assert!(f.saved.is_none());
    assert!(matches!(f.run(Command::Apply).unwrap(), Outcome::Save(_)));
    f.editor.finish_save(Err("disk full".into()));
    assert!(
        f.editor
            .controls(None, &f.app)
            .notice
            .unwrap()
            .contains("disk full")
    );
    assert!(f.editor.draft.is_some());
    f.apply();
    let data = f.saved.as_ref().unwrap().to_string();
    assert!(!data.contains("private"));
    assert!(!data.contains(&closed.to_string()));
    f.frame = WorkspaceRecord::new(kind::GRAPH, f.graph);
    f.reading = Workbench::new();
    f.editor = Editor::default();
    let Outcome::Open(layout) = f.run(Command::Open("Study".into())).unwrap() else {
        panic!()
    };
    let Restored { frame, reading, .. } = *layout;
    assert!(frame.focused(kind::ROSTER));
    assert_eq!(
        reading.open_members(),
        [Uuid::from_u128(1), Uuid::from_u128(2)]
    );
    assert_eq!(
        reading.document_for_view(Uuid::from_u128(2)),
        Uuid::from_u128(1)
    );
}

#[test]
fn reject_missing_members_or_tools_without_applying_half_a_layout() {
    let mut f = Fixture::new();
    f.run(Command::Create("Study".into())).unwrap();
    f.apply();
    f.frame = WorkspaceRecord::new(kind::GRAPH, f.graph);
    f.reading = Workbench::new();
    let before = f.saved.clone();
    f.app = Application::load(crate::application::STOCK, [kind::GRAPH, kind::WORKBENCH]).unwrap();
    f.present.clear();
    let error = f.run(Command::Open("Study".into())).err().unwrap();
    assert!(error.contains(kind::ROSTER), "{error}");
    assert!(error.contains(&Uuid::from_u128(1).to_string()), "{error}");
    assert_eq!(before, f.saved);
    assert!(!f.frame.active(kind::ROSTER));
    assert_eq!(f.reading.tile_count(), 0);
}

#[test]
fn undo_redo_and_discard_do_not_publish_a_draft() {
    let mut f = Fixture::new();
    f.run(Command::Create("Study".into())).unwrap();
    f.apply();
    let before = f.saved.clone();
    f.run(Command::Edit("Study".into())).unwrap();
    f.reading.close_tile(Uuid::from_u128(2));
    f.run(Command::Capture).unwrap();
    let changed = |f: &Fixture| {
        f.editor
            .controls(f.saved.as_ref(), &f.app)
            .draft
            .unwrap()
            .changed
    };
    assert!(changed(&f));
    f.run(Command::Undo).unwrap();
    assert!(!changed(&f));
    f.run(Command::Redo).unwrap();
    assert!(changed(&f));
    f.run(Command::Discard).unwrap();
    assert_eq!(before, f.saved);
    f.run(Command::Edit("Study".into())).unwrap();
    f.run(Command::Capture).unwrap();
    f.apply();
    let Outcome::Open(layout) = f.run(Command::Open("Study".into())).unwrap() else {
        panic!()
    };
    assert_eq!(layout.reading.tile_count(), 1);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn desktop_restores_closed_views_from_a_cold_catalog() {
    use crate::{
        action::{Action, Effect},
        app::App,
    };
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_owned());
    app.update(Action::OpenAddress("https://named.test/one".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(member));
    app.update(Action::DuplicateView);
    let pane = app.active_pane.unwrap();
    let expected = app.workbench_for_pane(pane).unwrap().open_members();
    assert_eq!(expected.len(), 2);
    save_notes(&mut app);
    app.update(Action::CloseWorkbenchTile);
    assert_eq!(app.workbench_for_pane(pane).unwrap().tile_count(), 1);
    app.update(Action::DuplicateView);
    let later = app.focused_read_target().unwrap().id();
    assert!(!expected.contains(&later));
    app.update(Action::CloseWorkbenchTile);
    app.reading.named = native::Personal::load(
        &app.session_dir(),
        &app.project.workspace_key(),
        app.graph_runtimes.active_graph(),
    );
    let effects = app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert!(
        effects.contains(&Effect::SaveSession),
        "{:?}",
        app.reading.named.controls(&app.project)
    );
    let restored = app.workbench_for_pane(pane).unwrap();
    assert_eq!(restored.open_members(), expected);
    assert_eq!(restored.document_for_view(later), member);
}

#[cfg(not(target_arch = "wasm32"))]
fn save_notes(app: &mut crate::app::App) {
    save_with_opening(app, Opening::Current);
}

#[cfg(not(target_arch = "wasm32"))]
fn save_with_opening(app: &mut crate::app::App, opening: Opening) {
    use crate::action::{Action, Effect};
    app.update(Action::NamedArrangement(Command::Create("Notes".into())));
    app.update(Action::NamedArrangement(Command::OpensOn(opening)));
    let effects = app.update(Action::NamedArrangement(Command::Apply));
    let write = effects
        .into_iter()
        .find_map(|e| match e {
            Effect::SaveArrangement(write) => Some(write),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{:?}", app.reading.named.controls(&app.project)));
    app.write_arrangement(*write);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn named_live_layout_recalls_the_saved_document_without_sharing_the_peer_history() {
    use crate::action::{Action, ContentControl, Effect};
    let root = tempfile::tempdir().unwrap();
    let mut app = crate::app::App::test_stub_at(root.path().to_owned());
    app.update(Action::OpenAddress("https://named.test/one".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(member));
    let source = app.focused_read_target().unwrap();
    let facts = crate::content::ContentFacts {
        engine: inker::routing::ENGINE_SCRYING_WEB.into(),
        lane: crate::content::ContentLane::Surface,
        structure: None,
        lineage: None,
        capabilities: Default::default(),
    };
    app.content.note_live(member, Some(facts.clone()));
    app.update(Action::DuplicateView);
    let second = app.focused_read_target().unwrap();
    app.content.note_live(second.id(), Some(facts));
    app.update(Action::ContentNavigationCommitted {
        member: second.id(),
        url: "https://named.test/two".into(),
    });
    let saved = app.live_document(second);
    assert_ne!(member, saved);
    save_notes(&mut app);
    app.update(Action::ContentNavigationCommitted {
        member: second.id(),
        url: "https://named.test/three".into(),
    });
    assert_ne!(app.live_document(second), saved);
    let effects = app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert!(
        effects.contains(&Effect::ControlContent {
            node: second.id(),
            control: ContentControl::Navigate("https://named.test/two".into()),
        }),
        "{effects:?}"
    );
    assert_eq!(app.live_document(second), saved);
    assert_eq!(app.live_document(source), member);
    assert_eq!(app.browser_command_target().unwrap().0, saved);
    use cambium::scope_navigation::HistoryTarget;
    assert!(matches!(app.scope_controls().back, Some(HistoryTarget::Trail(_))));
    assert!(app.tab_history_available(false));
    app.update(Action::NavBack);
    assert_ne!(app.live_document(second), saved);
    assert_eq!(app.live_document(source), member);
    assert!(matches!(app.scope_controls().forward, Some(HistoryTarget::Trail(_))));
    app.update(Action::NavForward);
    assert_eq!(app.live_document(second), saved);
    app.update(Action::ContentNavigationCommitted {
        member: second.id(),
        url: "https://named.test/four".into(),
    });
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    app.update(Action::NavBack);
    assert_eq!(app.scope_controls().back, None);
    assert!(!app.tab_history_available(false));
    app.update(Action::ContentNavigationCommitted {
        member: second.id(),
        url: "https://named.test/two".into(),
    });
    assert!(matches!(app.scope_controls().back, Some(HistoryTarget::Trail(_))));
    assert_eq!(app.live_document(source), member);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn opening_a_named_layout_restores_the_hidden_publisher_not_the_intervening_map() {
    use crate::{action::Action, panes::ActivityPlacement::Base};
    let root = tempfile::tempdir().unwrap();
    let mut app = crate::app::App::test_stub_at(root.path().to_owned());
    app.update(Action::OpenAddress("https://named.test/read".into()));
    app.update(Action::OpenInWorkbench);
    let read = app.focused_read_target().unwrap();
    app.update(Action::Activity(kind::INSPECTOR.into(), Base));
    let inspect = app.active_pane.unwrap();
    save_with_opening(&mut app, Opening::Activity(kind::INSPECTOR.to_owned()));
    app.update(Action::Activity(kind::GRAPH.into(), Base));
    let map = app.active_pane.unwrap();
    assert_eq!(app.primary_publisher(), Some(map));
    app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert_eq!(app.primary_publisher(), Some(read.pane));
    assert_eq!(app.active_pane, Some(inspect));
    assert!(app.frisket.showing(inspect));
    assert_eq!(
        app.follower_context(inspect).unwrap().member,
        Some(read.member)
    );
}

#[test]
fn named_placement_keeps_the_base_separate_from_a_focused_peer() {
    use crate::panes::ActivityPlacement::{Base, Beside};
    let mut f = Fixture::new();
    let base = f.frame.activity(kind::INSPECTOR, f.graph, Base).unwrap();
    let peer = f.frame.activity(kind::INSPECTOR, f.graph, Beside).unwrap();
    f.run(Command::Create("Compare".into())).unwrap();
    f.apply();
    f.frame = WorkspaceRecord::new(kind::GRAPH, f.graph);
    f.editor = Editor::default();
    let Outcome::Open(layout) = f.run(Command::Open("Compare".into())).unwrap() else {
        panic!()
    };
    let mut frame = layout.frame;
    assert_eq!(frame.current, peer);
    assert_eq!(frame.layout.base_activity().unwrap().as_str(), kind::GRAPH);
    assert_eq!(frame.layout.drawer_tile(None), None);
    frame.activity(kind::WORKBENCH, f.graph, Base).unwrap();
    assert!(frame.layout.showing(peer));
    assert!(!frame.layout.showing(base));
    assert_eq!(
        frame.activity(kind::INSPECTOR, f.graph, Base).unwrap(),
        base
    );
    assert!(frame.layout.showing(peer));
}

mod openings;
#[cfg(not(target_arch = "wasm32"))]
mod crossings;
