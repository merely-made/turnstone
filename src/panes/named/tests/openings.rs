use super::*;
use crate::panes::ActivityPlacement::{Base, Beside};

fn named(role: &str) -> Opening {
    Opening::Activity(role.to_owned())
}

impl Fixture {
    fn open(&mut self, name: &str) -> Restored {
        let Outcome::Open(layout) = self.run(Command::Open(name.into())).unwrap() else {
            panic!("Expected a candidate workspace")
        };
        *layout
    }

    fn choice(&self) -> Opening {
        self.editor
            .controls(self.saved.as_ref(), &self.app)
            .draft
            .unwrap()
            .opening
    }
}

#[test]
fn current_read_uses_the_named_documents_and_split_not_the_focused_peer_or_old_page() {
    let mut f = Fixture::new();
    let [a, b, c] = [10, 11, 12].map(Uuid::from_u128);
    f.present.extend([a, b, c]);
    f.reading = Workbench::new();
    f.reading.open_split(&[b, c]);
    f.frame = WorkspaceRecord::new(kind::GRAPH, f.graph);
    let inspect = f.frame.activity(kind::INSPECTOR, f.graph, Beside).unwrap();
    f.run(Command::Create("Compare".into())).unwrap();
    assert_eq!(f.choice(), Opening::Current);
    f.apply();

    f.reading = Workbench::new();
    f.reading.open_tile(a);
    let read = f.frame.activity(kind::WORKBENCH, f.graph, Base).unwrap();
    f.frame
        .layout
        .workspace_mut()
        .unwrap()
        .view_states
        .insert(read.0, Value::from("private"));
    f.frame.activity(kind::ROSTER, f.graph, Beside).unwrap();
    let next = f.frame.next_identity();
    let restored = f.open("Compare");
    assert_eq!(restored.reading.open_members(), [b, c]);
    assert_eq!(restored.reading.slot_views().count(), 2);
    let frame = restored.frame;
    let outer = frame.layout.outer_workspace().unwrap();
    assert_eq!(outer.base_pane(), Some(read));
    assert_eq!(outer.view_states[&read.0], "private");
    assert_eq!(frame.current, inspect);
    assert!(frame.reading_source());
    assert_eq!(next, frame.next_identity());
    assert!(!frame.active(kind::ROSTER));
    assert_eq!(f.reading.open_members(), [a]);
    assert_eq!(
        WorkspaceRecord::restore(serde_json::to_value(&frame).unwrap(), f.graph).unwrap(),
        frame
    );
}

#[test]
fn choices_are_local_undoable_and_survive_recapture_and_a_cold_editor() {
    let mut f = Fixture::new();
    f.run(Command::Create("Study".into())).unwrap();
    f.run(Command::OpensOn(named(kind::GRAPH))).unwrap();
    f.run(Command::Undo).unwrap();
    assert_eq!(f.choice(), Opening::Current);
    f.run(Command::Redo).unwrap();
    assert_eq!(f.choice(), named(kind::GRAPH));
    f.apply();
    f.run(Command::Edit("Study".into())).unwrap();
    f.run(Command::OpensOn(Opening::Current)).unwrap();
    f.run(Command::Discard).unwrap();
    f.frame.activity(kind::INSPECTOR, f.graph, Base).unwrap();
    f.run(Command::Edit("Study".into())).unwrap();
    f.run(Command::Capture).unwrap();
    assert_eq!(f.choice(), named(kind::GRAPH));
    f.apply();
    f.run(Command::Create("Other".into())).unwrap();
    assert_eq!(f.choice(), Opening::Current);
    f.apply();
    f.editor = Editor::default();
    assert!(f.open("Study").frame.focused(kind::GRAPH));
    assert!(f.open("Other").frame.focused(kind::INSPECTOR));
}

#[test]
fn old_snapshots_keep_the_saved_activity_even_after_a_new_capture() {
    let mut f = Fixture::new();
    f.frame.activity(kind::INSPECTOR, f.graph, Base).unwrap();
    f.run(Command::Create("Old".into())).unwrap();
    f.apply();
    f.saved.as_mut().unwrap()["layouts"]["Old"]
        .as_object_mut()
        .unwrap()
        .remove("opens_on")
        .unwrap();
    let old = f.frame.clone();
    f.frame.activity(kind::GRAPH, f.graph, Base).unwrap();
    assert_eq!(f.open("Old").frame, old);
    f.run(Command::Edit("Old".into())).unwrap();
    assert_eq!(f.choice(), named(kind::INSPECTOR));
    f.run(Command::Capture).unwrap();
    f.apply();
    let frame = f.open("Old").frame;
    assert!(frame.focused(kind::INSPECTOR));
    assert!(!frame.reading_source());
}

#[test]
fn only_an_optional_unavailable_choice_can_fall_back_and_the_preference_survives() {
    let mut f = Fixture::new();
    f.run(Command::Create("Study".into())).unwrap();
    f.run(Command::OpensOn(named(kind::INSPECTOR))).unwrap();
    f.apply();
    let saved = f.saved.clone();
    let stock = f.app.clone();
    f.app = Application::load(
        crate::application::STOCK,
        [kind::GRAPH, kind::WORKBENCH, kind::ROSTER],
    )
    .unwrap();
    let controls = f.editor.controls(f.saved.as_ref(), &f.app);
    assert_eq!(controls.choices.len(), 4);
    assert!(controls.names[0].1.as_ref().unwrap().contains("Inspect"));
    assert!(f.open("Study").frame.reading_source());
    assert!(f.editor.notice.as_ref().unwrap().contains("unavailable"));
    assert_eq!(f.saved, saved);
    f.run(Command::Edit("Study".into())).unwrap();
    assert!(f.run(Command::OpensOn(named(kind::TRAIL))).is_err());
    assert_eq!(f.choice(), named(kind::INSPECTOR));
    f.run(Command::Capture).unwrap();
    f.apply();
    f.present.clear();
    assert!(
        f.run(Command::Open("Study".into()))
            .err()
            .unwrap()
            .contains("document")
    );
    f.present.insert(Uuid::from_u128(1));
    f.app = stock;
    let restored = f.open("Study").frame;
    assert_eq!(
        restored.layout.base_activity().unwrap().as_str(),
        kind::INSPECTOR
    );
    assert!(restored.focused(kind::ROSTER));
    assert!(f.editor.notice.is_none());
}

#[test]
fn opening_choices_use_rail_activities_but_never_steal_the_matching_split() {
    let mut f = Fixture::new();
    let choices = f.editor.controls(None, &f.app).choices;
    assert_eq!(choices.len(), 10);
    for (opening, label) in choices {
        let Opening::Activity(role) = &opening else {
            continue;
        };
        f.frame = WorkspaceRecord::new(kind::GRAPH, f.graph);
        let peer = f.frame.activity(role, f.graph, Beside).unwrap();
        f.run(Command::Create(label.to_owned())).unwrap();
        f.run(Command::OpensOn(opening.clone())).unwrap();
        f.apply();
        let restored = f.open(label).frame;
        assert_eq!(restored.layout.base_activity().unwrap().as_str(), role);
        assert_ne!(
            restored.layout.outer_workspace().unwrap().base_pane(),
            Some(peer)
        );
        assert!(restored.layout.showing(peer));
        assert_eq!(restored.current, peer);
    }
}

#[test]
fn retained_follower_uses_the_live_publisher_when_it_survives() {
    let mut f = Fixture::new();
    f.frame.activity(kind::GRAPH, f.graph, Base).unwrap();
    f.run(Command::Create("Study".into())).unwrap();
    f.apply();
    f.frame.activity(kind::WORKBENCH, f.graph, Base).unwrap();
    let inspect = f.frame.activity(kind::INSPECTOR, f.graph, Base).unwrap();
    let frame = f.open("Study").frame;
    assert_eq!(frame.current, inspect);
    assert!(frame.reading_source());
    assert!(!frame.active(kind::WORKBENCH));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_followers_see_the_restored_read_not_map_and_a_pin_still_wins() {
    use crate::action::Action;
    use crate::pane_binding::{BindingChoice, BindingIntent};
    let root = tempfile::tempdir().unwrap();
    let mut app = crate::app::App::test_stub_at(root.path().to_owned());
    app.update(Action::OpenAddress("https://named.test/b".into()));
    app.update(Action::OpenInWorkbench);
    let b = app.focused_read_target().unwrap();
    app.update(Action::Activity(kind::GRAPH.into(), Base));
    let map = app.active_pane.unwrap();
    let a = app
        .with_graph_pane(map, |canvas| {
            let key = canvas.visit("https://named.test/a");
            canvas.graph().get_node(key).unwrap().id
        })
        .unwrap();
    app.graph_pane_select_member(map, a);
    app.publish_graph_context(map);
    app.update(Action::Activity(kind::INSPECTOR.into(), Beside));
    let inspect = app.active_pane.unwrap();
    assert_eq!(app.follower_context(inspect).unwrap().member, Some(a));
    save_notes(&mut app);
    app.update(Action::Activity(kind::WORKBENCH.into(), Base));
    app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert_eq!(app.primary_publisher(), Some(b.pane));
    assert_eq!(
        app.follower_context(inspect).unwrap().member,
        Some(b.member)
    );
    assert_eq!(app.graph_pane_focused_member(map), Some(a));
    // Pin is only admitted for the document actually being inspected.
    // Bind to Map first and prove that binding survives a separate open.
    let bind = |app: &mut crate::app::App, choice| {
        let intent = BindingIntent {
            pane: inspect,
            admission: app.pane_context.admission(),
            choice,
        };
        let effects = app.update(Action::SetPaneBinding(intent));
        assert!(effects.contains(&crate::action::Effect::SaveSession));
    };
    bind(&mut app, BindingChoice::FollowPane(map));
    app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert_eq!(app.follower_context(inspect).unwrap().member, Some(a));
    let graph = app.graph_for_pane(map).unwrap();
    bind(
        &mut app,
        BindingChoice::Pin {
            graph,
            member: Some(a),
        },
    );
    app.graph_pane_select_member(map, b.member);
    app.publish_graph_context(map);
    app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert_eq!(app.pane_binding_snapshot(inspect).unwrap().mode, "Pinned");
    assert_eq!(app.primary_publisher(), Some(b.pane));
    assert_eq!(app.follower_context(inspect).unwrap().member, Some(a));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn desktop_read_restores_b_and_c_after_a_without_moving_the_map() {
    use crate::action::{Action, Effect};
    let root = tempfile::tempdir().unwrap();
    let mut app = crate::app::App::test_stub_at(root.path().to_owned());
    let [a, b, c] = ["a", "b", "c"].map(|path| {
        app.graph_runtimes
            .visit(&format!("https://named.test/{path}"));
        app.graph_runtimes.focused_member().unwrap()
    });
    app.update(Action::Activity(kind::WORKBENCH.into(), Base));
    let read = app.active_pane.unwrap();
    app.workbench_for_pane_mut(read)
        .unwrap()
        .open_split(&[b, c]);
    app.update(Action::Activity(kind::GRAPH.into(), Base));
    let map = app.active_pane.unwrap();
    save_notes(&mut app);
    app.graph_pane_select_member(map, a);
    app.publish_graph_context(map);
    app.workbench_for_pane_mut(read).unwrap().clear_tiles();
    app.update(Action::ReadGraphMember(a));
    assert_eq!(app.focused_read_target().unwrap().member, a);
    let effects = app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert!(effects.contains(&Effect::SaveSession));
    assert_eq!(app.active_pane, Some(read));
    assert_eq!(app.graph_pane_focused_member(map), Some(a));
    assert_eq!(app.focused_read_target().unwrap().member, b);
    let restored = app.workbench_for_pane(read).unwrap();
    assert_eq!(restored.open_members(), [b, c]);
    assert_eq!(restored.slot_views().count(), 2);
    assert!(
        !app.tab_history_available(false),
        "opening B did not visit it from A"
    );
    assert!(matches!(
        app.scope_controls().back,
        Some(cambium::scope_navigation::HistoryTarget::Trail(_))
    ));
    for _ in 0..2 {
        assert!(app.update(Action::NavBack).contains(&Effect::SaveSession));
        assert_eq!(app.focused_read_target().unwrap().member, a);
        assert_eq!(app.workbench_for_pane(read).unwrap().open_members(), [a]);
        assert!(
            app.update(Action::NavForward)
                .contains(&Effect::SaveSession)
        );
        assert_eq!(app.focused_read_target().unwrap().member, b);
        assert_eq!(app.workbench_for_pane(read).unwrap().open_members(), [b, c]);
        assert_eq!(app.graph_pane_focused_member(map), Some(a));
    }
    app.update(Action::WorkbenchActivate(c));
    assert_eq!(app.focused_read_target().unwrap().member, c);
    assert!(
        !app.tab_history_available(false),
        "C must not inherit B on first focus"
    );
}
