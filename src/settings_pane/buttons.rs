//! Authoring is intentionally separate from dispatch. Preview uses inert faces.
use super::{controls_ui::*, *};
use crate::controls::{scripts::Script, *};
use cambium::TextInput;
use cambium::catalogue::ids;

const LABEL: usize = 0;
const ICON: usize = 1;
const CLICK: usize = 2;
const HOLD: usize = 3;
const SECONDARY: usize = 4;
const WHEEL_UP: usize = 5;
const WHEEL_DOWN: usize = 6;
const SHORTCUT: usize = 7;
const NAME: usize = 8;
const LUA: usize = 9;
const GRANTS: usize = 10;
const FILTER: usize = 11;
pub(super) const LABELS: [&str; 12] = [
    "Label",
    "Icon or mark",
    "Click",
    "Hold",
    "Secondary click",
    "Wheel up",
    "Wheel down",
    "Shortcut",
    "Script name",
    "Lua source",
    "Allowed command IDs (space separated)",
    "Find a command",
];

pub(crate) struct Draft {
    targets: std::collections::BTreeMap<String, crate::controls::subjects::Target>,
    base: u64,
    group: Group,
    placement: String,
    nav: bool,
    selected: usize,
    pub(super) fields: [TextInput; 12],
    pick: usize,
    scripted: bool,
    previous: Option<Script>,
    preview: visuals::Preview,
    editing: bool,
    definition_only: bool,
}
fn input(s: &str) -> TextInput {
    TextInput::new(s)
}
fn face() -> Face {
    Face {
        key: key(),
        ..Default::default()
    }
}
#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;
impl Draft {
    fn new(l: &Library, id: &str) -> Self {
        let nav = id == "navigation";
        let placement = l.toolbar.iter().find(|p| p.id == id);
        let source = placement.map_or(id, |p| p.source.as_str());
        let group = if nav {
            let make = |name: &str, icon: &str, cmd: &str, b: &Binding| Face {
                key: name.into(),
                label: name.into(),
                icon: icon.into(),
                binding: Binding {
                    command: cmd.into(),
                    ..b.clone()
                },
            };
            Group {
                id: "navigation".into(),
                name: "History".into(),
                division: l.compass.division,
                style: l.compass.style.clone().unwrap_or(Style {
                    shape: Shape::Capsule,
                    width: 60,
                    ..Default::default()
                }),
                members: vec![
                    make("Back", "‹", ids::NAV_BACK, &l.compass.back),
                    make("Forward", "›", ids::NAV_FORWARD, &l.compass.forward),
                ],
            }
        } else {
            l.definitions.get(source).cloned().unwrap_or_else(|| Group {
                id: key(),
                members: vec![face()],
                ..Default::default()
            })
        };
        let mut d = Self {
            base: l.revision,
            targets: l.targets.clone(),
            group,
            placement: placement.map_or(String::new(), |p| p.id.clone()),
            nav,
            selected: 0,
            fields: std::array::from_fn(|_| input("")),
            pick: if nav { HOLD } else { CLICK },
            scripted: false,
            previous: None,
            preview: Default::default(),
            editing: !id.is_empty(),
            definition_only: false,
        };
        d.select(0);
        d
    }
    fn select(&mut self, i: usize) {
        self.selected = i;
        let m = &self.group.members[i];
        let b = &m.binding;
        for (index, text) in [
            &m.label,
            &m.icon,
            &b.command,
            &b.hold,
            &b.secondary,
            &b.wheel_up,
            &b.wheel_down,
            &b.shortcut,
        ]
        .iter()
        .enumerate()
        {
            self.fields[index] = input(text);
        }
        self.previous = None;
        self.scripted = false;
    }
    fn text(&self, n: usize) -> String {
        self.fields[n].text().trim().to_owned()
    }
    fn current(&self) -> Face {
        Face {
            key: self.group.members[self.selected].key.clone(),
            label: self.text(LABEL),
            icon: self.text(ICON),
            binding: Binding {
                command: self.text(CLICK),
                secondary: self.text(SECONDARY),
                hold: self.text(HOLD),
                wheel_up: self.text(WHEEL_UP),
                wheel_down: self.text(WHEEL_DOWN),
                shortcut: self.text(SHORTCUT),
            },
        }
    }
    fn flush(&mut self) {
        self.group.members[self.selected] = self.current();
    }
    fn script(&self) -> Script {
        Script {
            id: self.text(CLICK),
            name: self.text(NAME),
            source: self.fields[LUA].text().to_owned(),
            grants: self.text(GRANTS),
        }
    }
}
pub(super) fn start(s: &mut SettingsState, id: &str) {
    s.bench.message.clear();
    s.bench.buttons = Some(Draft::new(&s.bench.personal.library(), id));
}
fn edit(s: &mut SettingsState) -> &mut Draft {
    s.bench.buttons.as_mut().expect("mounted button draft")
}
fn apply(s: &mut SettingsState, detach: bool, place: bool) -> Result<(), String> {
    let personal = s.bench.personal.clone();
    let lib = personal.library();
    let d = edit(s);
    if lib.revision != d.base {
        return Err("Layout changed. Reopen this button.".into());
    }
    d.flush();
    let mut g = d.group.clone();
    let mut next = (*lib).clone();
    let cmds = personal.commands();
    for face in &g.members {
        if face.label.is_empty() || face.binding.command.is_empty() {
            return Err("Each button needs a label and a click action.".into());
        }
        for id in face.binding.actions() {
            if !id.is_empty() && !cmds.contains_key(id) && !(d.scripted && id == d.text(CLICK)) {
                return Err(format!("Missing command: {id}"));
            }
        }
    }
    if d.nav {
        next.compass = Compass {
            style: Some(g.style),
            division: g.division,
            back: g.members[0].binding.clone(),
            forward: g.members[1].binding.clone(),
        };
    } else {
        if detach {
            g.id = key();
            for member in &mut g.members {
                member.key = key();
                // A local visual edit must not steal a shared shortcut.
                member.binding.shortcut.clear();
            }
        }
        for (source, member) in d.group.members.iter().zip(&g.members) {
            if let Some(t) = d.targets.get(&source.key) {
                next.targets.insert(member.key.clone(), t.clone());
            } else {
                next.targets.remove(&member.key);
            }
        }
        g.name = g
            .members
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        if let Some(p) = next.toolbar.iter_mut().find(|p| p.id == d.placement) {
            p.source = g.id.clone();
        } else if place {
            next.toolbar.push(Placement::new(g.id.clone()));
        }
        next.definitions.insert(g.id.clone(), g);
    }
    personal.check(&next)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        if d.scripted {
            d.script().admit(&personal, d.previous.as_ref())?;
        }
        personal.change(|lib| *lib = next)?;
    }
    #[cfg(target_arch = "wasm32")]
    personal.apply_button(next, d.scripted.then(|| d.script()), d.previous.as_ref())?;
    #[cfg(not(target_arch = "wasm32"))]
    start(s, "");
    #[cfg(target_arch = "wasm32")]
    { s.personal.applying = true; }
    Ok(())
}
fn save(s: &mut SettingsState, detach: bool, place: bool) {
    if let Err(reason) = apply(s, detach, place) {
        s.bench.message = format!("Not applied: {reason}");
    }
}
fn field_at(n: usize) -> SettingsView {
    field(LABELS[n], LABELS[n], move |s| &mut edit(s).fields[n])
}
include!("command_editor.rs");

fn script_edit(s: &mut SettingsState, fork: bool) {
    let personal = s.bench.personal.clone();
    let d = edit(s);
    let old = Script::read(&personal, &d.text(CLICK)).ok();
    load_script(d, old, fork);
}
fn load_script(d: &mut Draft, old: Option<Script>, fork: bool) {
    let mut draft = if d.scripted {
        d.script()
    } else {
        old.clone().unwrap_or_else(Script::new)
    };
    if fork {
        draft.id = Script::new().id;
        draft.name = format!("{} copy", draft.name);
    }
    d.fields[CLICK] = input(&draft.id);
    d.fields[NAME] = input(&draft.name);
    d.fields[LUA] = input(&draft.source);
    d.fields[GRANTS] = input(&draft.grants);
    d.previous = if fork { None } else { old };
    d.scripted = true;
}
fn usage(lib: &Library, id: &str) -> String {
    if id.trim().is_empty() {
        return "No command selected".into();
    }
    let mut uses = vec![];
    for (key, g) in &lib.definitions {
        for m in &g.members {
            if m.binding.actions().contains(&id) {
                let n = lib.occurrences(key);
                let unit = if n == 1 { "placement" } else { "placements" };
                uses.push(format!("{} ({n} {unit})", m.label));
                if !m.binding.shortcut.is_empty() && m.binding.command == id {
                    uses.push(m.binding.shortcut.clone());
                }
            }
        }
    }
    for (label, b) in [
        ("Back", &lib.compass.back),
        ("Forward", &lib.compass.forward),
    ] {
        if b.actions().contains(&id) {
            uses.push(label.into());
        }
    }
    if uses.is_empty() {
        "Unused".into()
    } else {
        format!("Used by {}", uses.join(", "))
    }
}
fn library(s: &SettingsState, l: &Library) -> SettingsView {
    let mut out = vec![
        title("Buttons"),
        row(vec![
            command_link(
                "Workflows",
                &crate::controls::places::Role::Builtin(crate::controls::places::WORKFLOWS)
                    .command("open"),
            ),
            command_link(
                "Personal panes",
                &crate::controls::places::Role::Builtin(crate::controls::places::PICKER)
                    .command("open"),
            ),
        ]),
        row(vec![
            press("New button", "create-button", |s| start(s, "new")),
            press("Back and Forward", "customize-navigation", |s| {
                start(s, "navigation")
            }),
            press("Restore navigation", "restore-navigation", |s| {
                s.bench.change(|l| l.compass = Compass::default())
            }),
            press("Undo layout", "undo-button", |s| {
                s.bench.message = s.bench.personal.undo().err().unwrap_or_default()
            }),
            press("Done", "close-customize", |s| s.bench.buttons = None),
        ]),
    ];
    out.push(note(
        "Toolbar · removing a placement keeps the command and shortcut.",
    ));
    for p in &l.toolbar {
        let Some(g) = l.definitions.get(&p.source) else {
            continue;
        };
        let id = p.id.clone();
        let mut controls = vec![press(&g.name, "edit-placement", move |s| start(s, &id))];
        for op in ["Earlier", "Later", "Duplicate", "Remove"] {
            let id = p.id.clone();
            controls.push(press(op, op, move |s| {
                s.bench.change(|l| {
                    let Some(i) = l.toolbar.iter().position(|p| p.id == id) else {
                        return;
                    };
                    match op {
                        "Earlier" if i > 0 => l.toolbar.swap(i, i - 1),
                        "Later" if i + 1 < l.toolbar.len() => l.toolbar.swap(i, i + 1),
                        "Duplicate" => {
                            let copy = Placement::new(l.toolbar[i].source.clone());
                            l.toolbar.insert(i + 1, copy);
                        },
                        "Remove" => {
                            l.toolbar.remove(i);
                        },
                        _ => {},
                    }
                })
            }));
        }
        out.push(row(controls));
    }
    out.push(title("Library"));
    for (id, g) in &l.definitions {
        let (a, b, c) = (id.clone(), id.clone(), id.clone());
        out.push(row(vec![
            press(&g.name, id, move |s| start(s, &a)),
            press("Add to toolbar", "put-button", move |s| {
                s.bench
                    .change(|l| l.toolbar.push(Placement::new(b.clone())))
            }),
            press("Add to pane", "add-button", move |s| s.bench.add(c.clone())),
        ]));
    }
    if let Some(e) = s.bench.personal.error() {
        out.push(note(e));
    }
    stack(out)
}
#[path = "button_appearance.rs"]
mod visuals;
pub(super) fn view(s: &SettingsState, d: &Draft) -> SettingsView {
    let l = s.bench.personal.library();
    if !d.editing {
        return library(s, &l);
    }
    if d.definition_only {
        return definition_view(d, &l);
    }
    let used = l.occurrences(&d.group.id);
    let mut out = vec![title(if d.nav {
        "Back and Forward"
    } else {
        "Edit button"
    })];
    let mut actions = vec![press("Cancel", "cancel-button", |s| start(s, ""))];
    if !d.placement.is_empty() && used > 1 {
        actions.push(press("Apply here only", "detach", |s| save(s, true, true)));
    }
    actions.push(press(
        if used > 1 { "Apply to all" } else { "Apply" },
        "apply-button",
        |s| save(s, false, true),
    ));
    if !d.nav && d.placement.is_empty() {
        actions.push(press("Save to library", "save-button", |s| {
            save(s, false, false)
        }));
    }
    out.push(row(actions));
    out.push(visuals::preview(d, &s.bench.personal));
    out.push(note(format!(
        "{used} {} · {}",
        if used == 1 { "placement" } else { "placements" },
        usage(&l, &d.text(CLICK))
    )));
    let mut members = vec![];
    for (i, m) in d.group.members.iter().enumerate() {
        members.push(press(
            &format!("{} {}", i + 1, m.label),
            "select-member",
            move |s| {
                let d = edit(s);
                if !d.scripted {
                    d.flush();
                    d.select(i);
                }
            },
        ));
    }
    if !d.nav && !d.scripted {
        members.push(press("Add region", "add-member", |s| {
            let d = edit(s);
            d.flush();
            d.group.members.push(face());
            d.select(d.group.members.len() - 1);
        }));
        if d.group.members.len() > 1 {
            members.push(press("Remove region", "remove-member", |s| {
                let d = edit(s);
                d.group.members.remove(d.selected);
                d.select(0);
            }));
        }
    }
    out.push(row(members));
    if !d.nav {
        out.extend([field_at(LABEL), field_at(ICON)]);
    } else {
        out.push(note("Primary navigation and its live arrows stay fixed. Blank hold and secondary open history."));
    }
    let mut binding = vec![];
    for (i, label) in LABELS
        .iter()
        .enumerate()
        .take(WHEEL_DOWN + 1)
        .skip(if d.nav { HOLD } else { CLICK })
    {
        binding.push(press(
            &format!("{}{}", if d.pick == i { "✓ " } else { "" }, label),
            label,
            move |s| edit(s).pick = i,
        ));
    }
    out.push(row(binding));
    if !d.nav {
        out.push(targets(s, d));
    }
    if !d.scripted || d.pick != CLICK {
        out.push(field_at(d.pick));
    }
    out.push(field_at(FILTER));
    let filter = d.text(FILTER).to_lowercase();
    let mut choices = vec![];
    for (id, name) in s
        .bench
        .personal
        .commands()
        .into_iter()
        .filter(|(id, name)| format!("{id} {name}").to_lowercase().contains(&filter))
        .take(12)
    {
        let label = format!("{name} · {id}");
        choices.push(press(&label, "choose-action", move |s| {
            let d = edit(s);
            if d.pick == CLICK {
                if d.scripted {
                    return;
                }
                if d.text(LABEL).is_empty() {
                    d.fields[LABEL] = input(&name);
                }
            }
            d.fields[d.pick] = input(&id);
        }));
    }
    out.push(row(choices));
    if !d.nav {
        out.push(field_at(SHORTCUT));
        if d.scripted {
            out.push(note(format!("Personal Lua · {} · current focus and selection · grant only the IDs below. Apply admits this revision.",d.text(CLICK))));
            out.extend([field_at(NAME), field_at(LUA), field_at(GRANTS)]);
            if let Err(reason) = d.script().validate() {
                out.push(note(reason));
            }
        }
        let shared = Script::read(&s.bench.personal, &d.text(CLICK)).is_ok();
        if shared || d.scripted {
            out.push(press("Fork script", "fork-script", |s| {
                script_edit(s, true)
            }));
        }
        if !d.scripted {
            out.push(press(
                if shared {
                    "Edit shared script"
                } else {
                    "New script"
                },
                "edit-script",
                |s| script_edit(s, false),
            ));
        }
    }
    out.extend(visuals::appearance(d));
    stack(out)
}

include!("target_picker.rs");
