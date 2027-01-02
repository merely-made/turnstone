use super::*;
use crate::settings_pane::SettingsPane;

#[test]
fn cancel_incomplete_apply_copy_and_local_changes_remain_separate() {
    let dir = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(dir.path().into());
    pane.runner.update(|s| {
        start(s, "new");
        assert!(apply(s, false, true).is_err());
        let draft = edit(s);
        draft.fields[LABEL] = input("Fit");
        draft.fields[CLICK] = input(ids::VIEW_FIT);
        draft.fields[HOLD] = input("nav:forward-history");
        draft.fields[SHORTCUT] = input("Ctrl+Alt+J");
        draft.group.style.radius = 10;
    });
    let _ = pane.scene(460, 820, 1.);
    pane.runner.update(|s| {
        apply(s, false, true).unwrap();
        let handle = s.bench.personal.clone();
        let source = handle.library().toolbar[0].source.clone();
        handle
            .change(|l| l.toolbar.push(Placement::new(&source)))
            .unwrap();
        let second = handle.library().toolbar[1].id.clone();
        start(s, &second);
        edit(s).group.style.radius = 17;
        start(s, "");
        assert_eq!(handle.library().definitions[&source].style.radius, 10);
        start(s, &second);
        edit(s).group.style.radius = 17;
        edit(s).fields[ICON] = input("F");
        apply(s, true, true).unwrap();
        let lib = handle.library();
        let a = &lib.definitions[&source];
        let b = &lib.definitions[&lib.toolbar[1].source];
        assert_ne!(a.members[0].key, b.members[0].key);
        assert_eq!(a.style.radius, 10);
        assert_eq!(b.style.radius, 17);
        assert_eq!(a.members[0].binding.command, b.members[0].binding.command);
        assert!(b.members[0].binding.shortcut.is_empty());
        assert_eq!(a.members[0].binding.shortcut, "Ctrl+Alt+J");
        assert_eq!(b.members[0].icon, "F");
        handle.undo().unwrap();
        assert_eq!(handle.library().occurrences(&source), 2);
    });
}
#[test]
fn cancelled_lua_drafts_leave_the_pack_registry_and_bindings_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(dir.path().into());
    let personal = crate::controls::personal::Personal::open(dir.path());
    personal.connect(
        Some(std::sync::Arc::new(crate::command_packs::open(dir.path()))),
        vec![],
    );
    pane.runner.update(|s| {
        s.bench.personal = personal.clone();
        start(s, "new");
        script_edit(s, false);
        let d = edit(s);
        d.fields[NAME] = input("Local fit");
        d.fields[LABEL] = input("Local fit");
        d.fields[LUA] = input(r#"command("view:fit", "")"#);
        d.fields[GRANTS] = input("view:fit");
    });
    let _ = pane.scene(440, 700, 1.);
    pane.runner.update(|s| start(s, ""));
    assert!(!personal.commands().values().any(|v| v == "Local fit"));
    assert!(personal.library().definitions.is_empty());
    assert!(!dir.path().join("personal-commands").exists());
}
#[test]
fn edit_a_named_command_without_placing_a_button_or_replacing_a_newer_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(dir.path().into());
    let personal = crate::controls::personal::Personal::open(dir.path());
    personal.connect(
        Some(std::sync::Arc::new(crate::command_packs::open(dir.path()))),
        vec![],
    );
    pane.runner.update(|s| {
        s.bench.personal = personal.clone();
        definition(s, None);
        let d = edit(s);
        d.fields[NAME] = input("Frame");
        d.fields[LUA] = input(r#"command("view:fit", "")"#);
        d.fields[GRANTS] = input("view:fit");
        let expected = d.script();
        save_definition(s).unwrap();
        assert!(personal.library().toolbar.is_empty());
        assert_eq!(Script::read(&personal, &expected.id).unwrap(), expected);
        s.bench.buttons = None;
        definition(s, Some(&expected.id));
        assert_eq!(edit(s).previous.as_ref(), Some(&expected));
        let mut newer = expected.clone();
        newer.name = "Revised frame".into();
        newer.admit(&personal, Some(&expected)).unwrap();
        assert!(save_definition(s).is_err());
        assert_eq!(Script::read(&personal, &expected.id).unwrap(), newer);
        assert!(personal.library().definitions.is_empty());
    });
}

#[test]
fn conflicting_shortcuts_never_replace_a_live_command() {
    let dir = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(dir.path().into());
    let reserved = crate::shell_services::KeyChord::parse("Ctrl+Shift+K").unwrap();
    pane.runner.update(|s| {
        s.bench.personal.connect(None, vec![reserved]);
        start(s, "new");
        let d = edit(s);
        d.fields[LABEL] = input("Fit");
        d.fields[CLICK] = input(ids::VIEW_FIT);
        d.fields[SHORTCUT] = input("shift+ctrl+k");
        assert!(apply(s, false, true).unwrap_err().contains("Shortcut"));
        assert!(s.bench.personal.library().toolbar.is_empty());
    });
}
