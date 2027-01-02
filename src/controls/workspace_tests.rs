use super::{places::*, subjects::*, workflows::*, *};
use crate::{
    action::{Action, Effect},
    app::App,
    panes::{ActivityPlacement::*, kind},
};
#[cfg(feature = "authoring")]
#[test]
fn targeting_read_from_another_pane_keeps_focus_and_original_source() {
    let mut app = App::test_stub();
    app.personal = personal::Personal::default();
    app.update(Action::OpenAddress("https://example.test/first".into()));
    let first = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(first));
    let read = app
        .control_sources()
        .rows
        .into_iter()
        .find(|s| s.subject.starts_with(&first.to_string()) && s.zoom.is_some())
        .unwrap();
    let member = key();
    let group = Group {
        id: key(),
        name: "Bound".into(),
        members: vec![Face {
            key: member.clone(),
            label: "Clip".into(),
            binding: Binding {
                command: "knot:clip-to-notebook".into(),
                secondary: "page:zoom-in".into(),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    app.personal
        .change(|l| {
            l.targets.insert(
                member.clone(),
                Target {
                    rule: Rule::Pin(read.subject.clone()),
                    reading: Reading::Zoom,
                },
            );
            l.definitions.insert(group.id.clone(), group.clone());
        })
        .unwrap();
    app.update(Action::Activity(kind::GRAPH.into(), Beside));
    let focus = app.active_pane;
    assert_ne!(app.control_sources().active, read.pane);
    let projected = app.projected_controls();
    let binding = &projected.definitions[&group.id].members[0].binding;
    assert!(
        matches!(app.targeted(&binding.secondary), Some(Action::PageZoomSet {target, ..}) if target.member == first)
    );
    let effects = app.update(Action::InvokeNamed(binding.command.clone()));
    assert!(effects.iter().any(|effect| matches!(effect, Effect::ClipToNotebook(request) if request.source.member() == first)));
    assert_eq!(app.active_pane, focus);
    let mut program = vec![];
    app.workflow_dispatch(Action::InvokeNamed(binding.command.clone()), &mut program)
        .unwrap();
    assert!(program.iter().any(|effect| matches!(
        effect, Effect::ClipToNotebook(request)
        if request.source.member() == first && request.review && !request.choose
    )));
    app.personal
        .change(|l| {
            l.targets.remove(&member);
        })
        .unwrap();
    assert!(app.dispatch_binding(&binding.command).is_none());
}

#[test]
fn pins_for_two_views_of_one_document_have_distinct_readouts() {
    let doc = uuid::Uuid::parse_str("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb").unwrap();
    let other = uuid::Uuid::parse_str("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa").unwrap();
    let a = Source {
        pane: "1".into(),
        subject: format!("{doc}/{doc}"),
        ..Default::default()
    };
    let b = Source {
        pane: "1".into(),
        subject: format!("{doc}/{other}"),
        ..Default::default()
    };
    assert_ne!(a.describe(), b.describe());
}

fn circuit(name: &str) -> Program {
    Program {
        name: name.into(),
        ..Default::default()
    }
}
fn library() -> Library {
    Library {
        version: 1,
        ..Default::default()
    }
}
fn run_all(run: &mut Run) -> Vec<String> {
    let mut issued = vec![];
    while !run.done() {
        run.advance(|cmd| {
            issued.push(cmd.to_owned());
            Ok(())
        })
    }
    issued
}
#[test]
fn pinned_child_revision_wires_branch_join_and_toml_do_not_depend_on_row_order() {
    let mut l = library();
    let mut child = circuit("Child");
    child.append(Op::Command("first".into()));
    let mut child = l.activate(child).unwrap();
    let mut parent = circuit("Parent");
    parent.append(Op::Flag(true));
    parent.append(Op::Child(child.id.clone()));
    parent.steps[1].when = Some(("s1".into(), true));
    parent.append(Op::Command("wrong arm".into()));
    parent.steps[2].when = Some(("s1".into(), false));
    parent.append(Op::Choose("s1".into(), "s2".into(), "s3".into()));
    parent.steps.reverse();
    let p = Program::decode(&parent.encode().unwrap()).unwrap();
    assert_eq!(parent, p);
    let p = l.activate(p).unwrap();
    let mut old = Run::start(&l, &p.id, Sources::default()).unwrap();
    old.advance(|_| panic!());
    child.steps[0].op = Op::Command("second".into());
    l.activate(child).unwrap();
    let mut fresh = Run::start(&l, &p.id, Sources::default()).unwrap();
    assert_eq!(run_all(&mut old), ["first"]);
    assert_eq!(run_all(&mut fresh), ["second"]);
    assert_eq!(fresh.trace.status, "Finished: true");
    assert!(old.trace.steps.iter().any(|s| s.contains("Child@1")));
    assert!(fresh.trace.steps.iter().any(|s| s.contains("Child@2")));
    let mut refused = Run::start(&l, &p.id, Sources::default()).unwrap();
    while !refused.done() {
        refused.advance(|_| Err("revoked".into()))
    }
    assert_eq!(refused.trace.status, "Stopped: revoked");
    assert!(run_all(&mut refused).is_empty());
}
#[test]
fn untyped_wires_recursive_children_dangling_effects_and_stale_edits_are_inert() {
    let mut l = library();
    let mut p = circuit("Invalid");
    p.append(Op::Text("x".into()));
    p.append(Op::Not("s1".into()));
    assert!(l.activate(p.clone()).is_err());
    p.steps[0].op = Op::Child(p.id.clone());
    assert!(l.activate(p.clone()).is_err());
    p.steps[0].op = Op::Flag(true);
    p.steps[1].after = vec!["s2".into()];
    assert!(l.activate(p.clone()).is_err());
    p.steps[1].after.clear();
    p.steps[0].op = Op::Command("effect".into());
    p.steps[1].op = Op::Command("race".into());
    assert!(l.activate(p.clone()).is_err());
    p.steps[1].after.push("s1".into());
    let saved = l.activate(p.clone()).unwrap();
    assert!(l.activate(p).is_err());
    assert_eq!(l.workflows, [saved]);
}
#[test]
fn stale_or_missing_targets_never_inherit_focus_and_every_gesture_is_bound() {
    let mut l = library();
    let key = key();
    let group = Group {
        id: "dial".into(),
        name: "dial".into(),
        members: vec![Face {
            key: key.clone(),
            binding: Binding {
                command: "a".into(),
                secondary: "b".into(),
                hold: "c".into(),
                wheel_up: "d".into(),
                wheel_down: "e".into(),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    l.definitions.insert(group.id.clone(), group);
    l.targets.insert(
        key.clone(),
        Target {
            rule: Rule::Follow("1".into()),
            reading: Reading::Zoom,
        },
    );
    let mut sources = Sources {
        active: "2".into(),
        rows: vec![
            Source {
                pane: "1".into(),
                subject: "A".into(),
                zoom: Some(135),
                ..Default::default()
            },
            Source {
                pane: "2".into(),
                subject: "A".into(),
                ..Default::default()
            },
        ],
    };
    sources.rows[0].witness = Some((12, 34));
    let view = l.presented(&sources);
    let m = &view.definitions["dial"].members[0];
    assert!(m.label.contains("135%"));
    for (cmd, expected) in m
        .binding
        .actions()
        .into_iter()
        .zip(["a", "b", "c", "d", "e"])
    {
        let (op, s) = l.resolve_bound(cmd, &sources).unwrap();
        assert_eq!((op, s.pane.as_str()), (expected, "1"));
    }
    sources.rows[0].witness = Some((13, 34));
    assert!(l.resolve_bound(&m.binding.command, &sources).is_none());
    sources.rows[0].witness = Some((12, 35));
    assert!(l.resolve_bound(&m.binding.command, &sources).is_none());
    sources.rows[0].witness = Some((12, 34));
    sources.rows[0].subject = "B".into();
    assert!(l.resolve_bound(&m.binding.command, &sources).is_none());
    let new = l.presented(&sources);
    assert_eq!(
        l.resolve_bound(
            &new.definitions["dial"].members[0].binding.command,
            &sources
        )
        .unwrap()
        .1
        .subject,
        "B"
    );
    l.targets.get_mut(&key).unwrap().rule = Rule::Pin("A".into());
    let pin = l.presented(&sources);
    let cmd = &pin.definitions["dial"].members[0].binding.command;
    assert_eq!(l.resolve_bound(cmd, &sources).unwrap().1.pane, "2");
    sources.rows.pop();
    assert!(l.resolve_bound(cmd, &sources).is_none());
}
#[test]
fn real_dynamic_panes_and_workflow_commands_use_workspace_placement_and_restore() {
    let mut app = App::test_stub();
    app.personal = personal::Personal::default();
    let id = key();
    let panel = Role::from_uuid(&id).unwrap();
    let search = key();
    let query = Role::from_uuid(&search).unwrap();
    let mut program = circuit("Open editor");
    program.append(Op::Command(Role::Builtin(WORKFLOWS).command("open")));
    app.personal
        .change(|lib| {
            lib.panels.push(Panel {
                id: id.clone(),
                name: "Panel".into(),
                blocks: vec![],
            });
            lib.queries.push(query::Query {
                id: search.clone(),
                name: "Search".into(),
                ..Default::default()
            });
            lib.rail.insert(panel.key().into_owned());
            lib.activate(program.clone()).unwrap();
        })
        .unwrap();
    assert_eq!(
        app.personal.library().pinned().collect::<Vec<_>>(),
        [(panel, "Panel".to_owned())]
    );
    assert!(app.surface_action("pane:zoom-dial").is_some());
    let invoke = |app: &mut App, id: String| app.update(Action::InvokeNamed(id));
    assert!(invoke(&mut app, panel.command("open")).contains(&Effect::SaveSession));
    let base = app.active_pane.unwrap();
    assert_eq!(
        app.pane_content(base).unwrap().kind_id().as_str(),
        panel.key()
    );
    invoke(&mut app, query.command("beside"));
    let split = app.active_pane.unwrap();
    assert_ne!(split, base);
    assert_eq!(
        app.pane_content(split).unwrap().kind_id().as_str(),
        query.key()
    );
    invoke(&mut app, program.command());
    assert_eq!(
        app.pane_content(app.active_pane.unwrap())
            .unwrap()
            .kind_id()
            .as_str(),
        WORKFLOWS
    );
    assert!(app.pane_content(split).is_some());
    let json = serde_json::to_vec(&app.frisket).unwrap();
    let restored: crate::panes::FrisketLayout = serde_json::from_slice(&json).unwrap();
    assert_eq!(restored, app.frisket);
    let ordinal = app.lenses.len();
    assert!(invoke(&mut app, panel.command("window")).contains(&Effect::OpenWindow { ordinal }));
    app.personal.change(|l| l.panels.clear()).unwrap();
    assert!(app.surface_action(&panel.command("open")).is_none());
    assert_eq!(app.personal.library().pinned().count(), 0);
    app.update(Action::Activity(kind::GRAPH.into(), Base));
    assert!(app.pane_content(split).is_some());
}

#[test]
fn copy_remaps_the_closure_recomputes_requirements_and_never_carries_grants() {
    let mut l = library();
    let mut child = circuit("child");
    child.append(Op::Command("provider:submit".into()));
    let child = l.activate(child).unwrap();
    let mut root = circuit("root");
    root.append(Op::Child(child.id.clone()));
    root.append(Op::Child(child.id.clone()));
    let root = l.activate(root).unwrap();
    let text = Package::export(&l, &root.id).unwrap();
    assert!(Package::review(&text.replacen("provider:submit", "other:write", 1)).is_err());
    let import = Package::review(&text).unwrap();
    let copy = import.copy(&mut l).unwrap();
    assert_ne!(copy.id, root.id);
    assert_eq!(copy.name, root.name);
    let names = l.published();
    assert_ne!(names[&copy.command()], names[&root.command()]);
    assert_eq!(l.workflows.len(), 4);
    assert_ne!(copy.steps[0].op, root.steps[0].op);
    assert_eq!(copy.steps[0].op, copy.steps[1].op);
    let mut paused = Run::start(&l, &copy.id, Default::default()).unwrap();
    paused.admit(|_| Some("grant v1".into()));
    paused.advance(|_| panic!());
    let mut desk = Desk::default();
    desk.paused = Some(paused);
    assert!(desk.continuation("circuit:typo").is_err());
    let mut paused = desk.continuation("circuit:resume").unwrap();
    paused.admit(|_| Some("grant v2".into()));
    assert!(paused.done());
    assert!(run_all(&mut paused).is_empty());
    let mut denied = Run::start(&l, &root.id, Default::default()).unwrap();
    denied.admit(|_| None);
    assert!(denied.done());
    assert!(denied.trace.status.contains("unavailable"));
}

#[test]
fn fit_a_pinned_map_from_a_settings_split_does_not_move_focus() {
    let mut app = App::test_stub();
    app.personal = personal::Personal::default();
    app.update(Action::Activity(kind::GRAPH.into(), Base));
    let pane = app.active_pane.unwrap();
    let samples = app.control_sources();
    let src = samples
        .rows
        .iter()
        .find(|s| s.pane.starts_with(&format!("{}/", pane.0)))
        .unwrap()
        .clone();
    let face = Face {
        key: key(),
        label: "Fit".into(),
        binding: Binding {
            command: "view:fit".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let group = Group {
        id: key(),
        name: "Fit".into(),
        members: vec![face.clone()],
        ..Default::default()
    };
    app.personal
        .change(|l| {
            l.definitions.insert(group.id.clone(), group.clone());
            l.targets.insert(
                face.key.clone(),
                Target {
                    rule: Rule::Pin(src.subject.clone()),
                    reading: Reading::Selection,
                },
            );
        })
        .unwrap();
    app.update(Action::Activity(kind::SETTINGS.into(), Beside));
    let active = app.active_pane;
    assert_ne!(active, Some(pane));
    let projected = app.projected_controls();
    let binding = &projected.definitions[&group.id].members[0].binding;
    let _ = app.graph_views.take_fit(pane);
    app.update(Action::InvokeNamed(binding.command.clone()));
    assert!(app.graph_views.take_fit(pane));
    assert_eq!(active, app.active_pane);
    app.personal
        .change(|l| {
            l.targets.clear();
        })
        .unwrap();
    app.update(Action::InvokeNamed(binding.command.clone()));
    assert!(!app.graph_views.take_fit(pane));
}

#[test]
fn offered_builtins_keep_their_declared_effects_and_confirmation() {
    for (_, action) in crate::action::palette_actions() {
        let Some(id) = crate::action::placement_id(&action) else {
            continue;
        };
        let (effect, destructive) = crate::action::command_metadata(&action);
        assert!(operations::accepts_offer(&id, effect, destructive), "{id}");
    }
}
