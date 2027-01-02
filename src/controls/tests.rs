use super::{query::*, *};

#[test]
fn contours_partition_once_and_do_not_accept_a_rectangular_hit() {
    let mut s = Style {
        shape: Shape::Capsule,
        ..Style::default()
    };
    let at = |p| Division::Row.member(&s, 2, p, (90., 30.));
    assert_eq!(at((0., 0.)), None);
    assert_eq!(at((44.999, 15.)), Some(0));
    assert_eq!(at((45., 15.)), Some(1));
    assert_eq!(at((90., 15.)), None);
    assert_eq!(
        Division::Column.member(&s, 2, (45., 15.), (90., 30.)),
        Some(1)
    );
    s.shape = Shape::Circle;
    for n in 1..=12 {
        for i in 0..n {
            let p = Division::Wedges.center(i, n, 40., 40.);
            assert_eq!(Division::Wedges.member(&s, n, p, (40., 40.)), Some(i));
        }
    }
    let wedge = |p| Division::Wedges.member(&s, 3, p, (40., 40.));
    assert_eq!(wedge((0., 0.)), None);
    assert_eq!(wedge((20., 20.)), Some(0));
    assert_eq!(wedge((12., 29.)), Some(1));
    assert_eq!(wedge((12., 12.)), Some(2));
    assert_eq!(wedge((f32::NAN, 5.)), None);
}
fn entry(id: &str) -> Entry {
    Entry {
        id: id.into(),
        kind: "setting".into(),
        section: "Omnibar".into(),
        description: "address bar".into(),
        changed: Some(true),
        here: true,
        ..Default::default()
    }
}
#[test]
fn query_matches_declarations_not_values_and_pins_are_local() {
    let mut items = vec![entry("c"), entry("b"), entry("a")];
    items[0].here = false;
    items[1].changed = None;
    let mut q = Query {
        terms: "address bar section:omni".into(),
        ..Default::default()
    };
    let sorted = |q: &Query| {
        q.select(&items)
            .iter()
            .map(|x| x.id.as_str())
            .collect::<Vec<_>>()
    };
    let other = q.clone();
    assert_eq!(sorted(&q), ["a", "b", "c"]);
    q.toggle_pin("c");
    q.toggle_exclusion("a");
    assert_eq!(sorted(&q), ["c", "b"]);
    q.scope = Scope::Here;
    assert_eq!(sorted(&q), ["b"]);
    q.changed = true;
    assert!(sorted(&q).is_empty());
    assert_eq!(sorted(&other), ["a", "b", "c"]);
}
#[test]
fn pin_position_only_while_editing_and_still_disclosed() {
    let old = vec!["a".into(), "b".into(), "c".into()];
    for (focus, pending, disclosed, keep) in [
        (true, true, true, true),
        (true, false, true, true),
        (false, true, true, true),
        (false, false, true, false),
        (true, true, false, false),
    ] {
        let mut now = vec!["c".into(), "d".into()];
        stabilize(&mut now, &old, |k| {
            k == "b" && disclosed && (focus || pending)
        });
        assert_eq!(now.get(1).map(String::as_str) == Some("b"), keep);
    }
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn profile_keeps_rules_not_results_and_refuses_lost_updates() {
    let root = tempfile::tempdir().unwrap();
    let a = personal::Personal::open(root.path());
    let b = personal::Personal::open(root.path());
    let q = Query {
        id: key(),
        name: "Changed".into(),
        changed: true,
        ..Default::default()
    };
    a.change(|l| l.queries.push(q.clone())).unwrap();
    assert!(b.change(|l| l.panels.clear()).is_err());
    assert_eq!(personal::Personal::open(root.path()).library().queries, [q]);
    a.undo().unwrap();
    assert!(
        personal::Personal::open(root.path())
            .library()
            .queries
            .is_empty()
    );
    std::fs::write(root.path().join("personal-controls/facets.json"), "bad").unwrap();
    let bad = personal::Personal::open(root.path());
    assert!(bad.change(|_| {}).is_err());
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn typed_lua_zoom_runs_through_a_real_grant_and_rejects_a_bad_batch() {
    use crate::{action::Action, app::App, command_packs, observe::AppEvent};
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().into());
    let host = std::sync::Arc::new(command_packs::open(root.path()));
    app.packs = Some(host.clone());
    let personal = app.personal.clone();
    personal.connect(Some(host), vec![]);
    app.update(Action::OpenAddress("https://example.com/zoom".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: "test.surface".into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: crate::content::DocumentCapabilityFacts {
                page_zoom: crate::content::CapabilityStatus::Partial {
                    detail: "zoom".into(),
                },
                ..Default::default()
            },
        }),
    );
    let mut script = scripts::Script::new();
    script.name = "Zoom to 150%".into();
    script.grants = page_zoom::SET.into();
    script.source = r#"command("page:zoom-set", 150)"#.into();
    script.admit(&personal, None).unwrap();
    assert_eq!(
        scripts::Script::read(&personal, &script.id).unwrap(),
        script
    );
    app.update(Action::InvokeNamed(script.id.clone()));
    assert!(
        app.unseen_events()
            .iter()
            .any(|e| matches!(e, AppEvent::PackRan { requests: 1, .. })),
        "{:?}",
        app.unseen_events()
    );
    assert_eq!(app.page_scale(app.focused_surface_session(member)), 1.5);
    let mut bad = script.clone();
    bad.source = r#"command("page:zoom-set", 200); command("page:zoom-set", 149)"#.into();
    bad.admit(&personal, Some(&script)).unwrap();
    let start = app.unseen_events().len();
    app.update(Action::InvokeNamed(bad.id));
    assert!(
        app.unseen_events()[start..]
            .iter()
            .any(|e| matches!(e, AppEvent::PackRefused(_)))
    );
    assert_eq!(app.page_scale(app.focused_surface_session(member)), 1.5);
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn inert_script_shared_binding_refusal_fork_and_revocation() {
    use crate::{action::Action, app::App, command_packs, observe::AppEvent};
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().into());
    let host = std::sync::Arc::new(command_packs::open(root.path()));
    app.packs = Some(host.clone());
    let personal = app.personal.clone();
    personal.connect(Some(host.clone()), vec![]);
    let mut script = scripts::Script::new();
    script.name = "Test fit".into();
    script.grants = "view:fit".into();
    script.source = r#"command("view:fit", "")"#.into();
    script.validate().unwrap();
    assert!(app.surface_action(&script.id).is_none());
    script.admit(&personal, None).unwrap();
    assert_eq!(
        scripts::Script::read(&personal, &script.id).unwrap(),
        script
    );
    let group = Group {
        id: key(),
        name: "Test".into(),
        members: vec![Face {
            key: key(),
            label: script.name.clone(),
            binding: Binding {
                command: script.id.clone(),
                shortcut: "Ctrl+Alt+J".into(),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    personal
        .change(|l| {
            l.definitions.insert(group.id.clone(), group.clone());
            for _ in 0..2 {
                l.toolbar.push(Placement::new(&group.id));
            }
        })
        .unwrap();
    let shortcut = crate::shell_services::KeyChord::parse("Alt+Ctrl+J").unwrap();
    assert_eq!(personal.shortcut(shortcut), Some(script.id.clone()));
    assert!(
        !app.unseen_events()
            .iter()
            .any(|e| matches!(e, AppEvent::PackRan { .. }))
    );
    let mut edit = script.clone();
    edit.source = "invalid !".into();
    assert!(edit.admit(&personal, Some(&script)).is_err());
    assert_eq!(
        scripts::Script::read(&personal, &script.id).unwrap(),
        script
    );
    app.update(Action::InvokeNamed(script.id.clone()));
    assert!(
        app.unseen_events()
            .iter()
            .any(|e| matches!(e, AppEvent::PackRan { requests: 1, .. }))
    );
    let mut fork = script.clone();
    fork.id = scripts::Script::new().id;
    fork.name = "Another fit".into();
    fork.admit(&personal, None).unwrap();
    assert_ne!(app.surface_action(&fork.id), app.surface_action(&script.id));
    let mut malformed = fork.clone();
    malformed.source = r#"command("view:fit", ""); command("view:fit", "ignored")"#.into();
    malformed.admit(&personal, Some(&fork)).unwrap();
    let start = app.unseen_events().len();
    app.update(Action::InvokeNamed(malformed.id.clone()));
    let events = app.unseen_events();
    let batch = &events[start..];
    assert!(
        batch
            .iter()
            .any(|e| matches!(e, AppEvent::PackRefused(why) if why.contains("takes no arguments")))
    );
    assert!(!batch.iter().any(|e| matches!(e, AppEvent::PackRan { .. })));
    fork.admit(&personal, Some(&malformed)).unwrap();
    edit = script.clone();
    edit.grants.clear();
    edit.admit(&personal, Some(&script)).unwrap();
    personal.change(|l| l.toolbar.clear()).unwrap();
    app.update(Action::InvokeNamed(personal.shortcut(shortcut).unwrap()));
    assert!(
        app.pack_status_lines()
            .join(" ")
            .contains("not granted view:fit")
    );
    assert_eq!(scripts::Script::read(&personal, &fork.id).unwrap(), fork);
}
