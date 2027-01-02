// Shared by the native and Web Settings surfaces. Editing a named command
// does not require creating, replacing or placing a button.
pub(super) fn definition(s: &mut SettingsState, id: Option<&str>) {
    if s.bench.buttons.is_some() {
        s.bench.message = "Finish the current button edit first.".into();
        return;
    }
    let original = match id.map(|id| Script::read(&s.bench.personal, id)).transpose() {
        Ok(original) => original,
        Err(reason) => {
            s.bench.message = reason;
            return;
        },
    };
    #[cfg(target_arch = "wasm32")]
    crate::web_tree::stage::command(
        s,
        turnstone::panes::RailCommand::Pane(turnstone::panes::kind::SETTINGS),
    );
    start(s, "new");
    edit(s).definition_only = true;
    load_script(edit(s), original, false);
}

#[cfg(target_arch = "wasm32")]
pub(super) fn import(
    s: &mut SettingsState,
    id: &str,
    name: &str,
    source: &str,
) -> Result<(), String> {
    if s.bench.buttons.is_some() {
        return Err("Finish the current edit before opening a file.".into());
    }
    definition(s, None);
    let d = edit(s);
    d.fields[CLICK] = input(id);
    d.fields[NAME] = input(name);
    d.fields[LUA] = input(source);
    Ok(())
}

fn save_definition(s: &mut SettingsState) -> Result<(), String> {
    let owner = s.bench.personal.clone();
    let draft = edit(s);
    if draft.base != owner.library().revision {
        return Err("Layout changed. Reopen this command.".into());
    }
    let script = draft.script();
    #[cfg(target_arch = "wasm32")]
    {
        owner.apply_button(
            (*owner.library()).clone(),
            Some(script),
            draft.previous.as_ref(),
        )?;
        s.personal.applying = true;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        script.admit(&owner, draft.previous.as_ref())?;
        start(s, "");
    }
    Ok(())
}

fn definition_view(d: &Draft, l: &Library) -> SettingsView {
    let mut out = vec![
        title("Personal Lua command"),
        note(d.text(CLICK)),
        note(usage(l, &d.text(CLICK))),
        field_at(NAME),
        field_at(LUA),
        field_at(GRANTS),
        note("For 150% zoom: grant page:zoom-set and use command(\"page:zoom-set\", 150)."),
        note("Save to make this command available to all its controls. Saving does not run it."),
        press("Cancel", "cancel-command", |s| s.bench.buttons = None),
    ];
    if let Err(reason) = d.script().validate() {
        out.push(note(reason));
    }

    out.push(press("Save command only", "save-command", |s| {
        if let Err(reason) = save_definition(s) {
            s.bench.message = reason;
        }
    }));
    stack(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn personal_projects(s: &SettingsState) -> SettingsView {
    let mut items = vec![press("New Lua command", "new-script", |s| {
        definition(s, None)
    })];
    // Do not read the filesystem to paint a list of commands. The editor
    // checks the actual project, manifest and grants on open and on save.
    for (id, label) in s.bench.personal.commands() {
        if id.starts_with("personal-") && id.ends_with(":run") {
            items.push(press(&format!("Edit {label}"), "edit-command", move |s| {
                definition(s, Some(&id));
            }));
        }
    }
    stack(items)
}
