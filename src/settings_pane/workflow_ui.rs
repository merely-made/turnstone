//! One draft; rendering a wire, a previous run, or the source cannot dispatch.
use super::{controls_ui::*, *};
use crate::controls::{key, subjects::Reading, workflows::*};
use cambium::TextInput;

pub(crate) struct Editor {
    draft: Program,
    mode: &'static str,
    selected: String,
    pub name: TextInput,
    pub toml: TextInput,
    pub search: TextInput,
    replay: Option<Trace>,
    cursor: usize,
    parents: Vec<Program>,
}
impl Default for Editor {
    fn default() -> Self {
        Self::new(Program::default())
    }
}
impl Editor {
    fn new(p: Program) -> Self {
        Self {
            name: TextInput::new(&p.name),
            selected: p.output.clone(),
            draft: p,
            mode: "List",
            toml: TextInput::new(""),
            search: TextInput::new(""),
            replay: None,
            cursor: 0,
            parents: vec![],
        }
    }
    fn read(&self) -> Result<Program, String> {
        if self.mode == "TOML" {
            let mut p = Program::decode(self.toml.text())?;
            if p.id != self.draft.id {
                p.id = key();
                p.revision = 0;
            } else if p.revision != self.draft.revision {
                return Err("Reopen this revision before editing".into());
            }
            Ok(p)
        } else {
            let mut p = self.draft.clone();
            p.name = self.name.text().trim().into();
            Ok(p)
        }
    }
    fn switch(&mut self, mode: &'static str) -> Result<(), String> {
        let p = self.read()?;
        if mode == "TOML" {
            self.toml = TextInput::new(&p.encode()?);
        }
        self.name = TextInput::new(&p.name);
        self.draft = p;
        self.mode = mode;
        Ok(())
    }
    fn add(&mut self, op: Op) {
        self.draft.append(op);
        self.selected = self.draft.output.clone();
    }
    fn selected(&mut self) -> Option<&mut Step> {
        self.draft.steps.iter_mut().find(|v| v.id == self.selected)
    }
}
fn edit(s: &mut SettingsState) -> &mut Editor {
    &mut s.bench.circuit
}
fn save(s: &mut SettingsState, copy: bool) -> Result<(), String> {
    let mut p = edit(s).read()?;
    if copy {
        p.id = key();
        p.revision = 0;
    }
    let personal = s.bench.personal.clone();
    let mut next = (*personal.library()).clone();
    let saved = next.activate(p)?;
    let run = Run::start(&next, &saved.id, Default::default())?;
    let commands = personal.commands();
    if let Some(missing) = run.commands.iter().find(|cmd| !commands.contains_key(*cmd)) {
        return Err(format!("Unknown operation: {missing}"));
    }
    personal.change(|l| *l = next)?;
    let parents = std::mem::take(&mut edit(s).parents);
    *edit(s) = Editor::new(saved);
    edit(s).parents = parents;
    Ok(())
}
fn add(label: &str, op: Op) -> SettingsView {
    press(label, "add-operation", move |s| edit(s).add(op.clone()))
}
fn operations(s: &SettingsState) -> SettingsView {
    let e = &s.bench.circuit;
    let text = e.search.text();
    let mut controls = vec![
        title("Add an operation"),
        field("Operation or value", "workflow-filter", |s| {
            &mut edit(s).search
        }),
    ];
    let last = e.selected.clone();
    controls.push(row(vec![
        add("Selection count", Op::Reading(Reading::Selection)),
        add("Subject", Op::Reading(Reading::Subject)),
        add("Pane name", Op::Reading(Reading::Pane)),
        add("True", Op::Flag(true)),
        add("False", Op::Flag(false)),
        add("Text", Op::Text(text.into())),
        add("Number", Op::Count(text.parse().unwrap_or(0))),
        add("Not", Op::Not(last.clone())),
        add("Equal", Op::Equal(last.clone(), String::new())),
        add("Join flags", Op::Both(last.clone(), String::new())),
        add("Choose", Op::Choose(last, String::new(), String::new())),
    ]));
    let filter = text.to_lowercase();
    let mut list = vec![];
    for (id, name) in s
        .bench
        .personal
        .commands()
        .into_iter()
        .filter(|(id, name)| format!("{id} {name}").to_lowercase().contains(&filter))
        .take(16)
    {
        let op = if let Some(child) = id.strip_prefix("workflow:") {
            Op::Child(child.into())
        } else {
            Op::Command(id)
        };
        list.push(add(&name, op));
    }
    controls.push(row(list));
    stack(controls)
}
fn wire(e: &Editor, target: &Step) -> SettingsView {
    let mut rows = vec![title(format!("Connect to {}", target.id))];
    for step in &e.draft.steps {
        if step.id == target.id {
            continue;
        }
        let src = &step.id;
        let mut ports = vec![note(format!("{src} →"))];
        for i in 0..target.op.inputs().len() {
            let src = src.clone();
            let label = if matches!(target.op, Op::Choose(..)) {
                ["Condition", "Then", "Else"][i].into()
            } else {
                format!("Input {}", i + 1)
            };
            ports.push(press(&label, "connect-port", move |s| {
                if let Some(t) = edit(s).selected() {
                    t.op.connect(i, src.clone())
                }
            }));
        }
        for expected in [true, false] {
            let src = src.clone();
            ports.push(press(
                if expected { "If true" } else { "If false" },
                "branch-arm",
                move |s| {
                    if let Some(t) = edit(s).selected() {
                        t.when = Some((src.clone(), expected))
                    }
                },
            ));
        }
        let src = src.clone();
        ports.push(press(
            if target.after.contains(&src) {
                "Disconnect after"
            } else {
                "Wait for"
            },
            "connect-after",
            move |s| {
                if let Some(t) = edit(s).selected() {
                    if t.after.contains(&src) {
                        t.after.retain(|i| i != &src)
                    } else {
                        t.after.push(src.clone())
                    }
                }
            },
        ));
        rows.push(row(ports))
    }
    rows.push(press("Always", "clear-condition", |s| {
        if let Some(t) = edit(s).selected() {
            t.when = None
        }
    }));
    stack(rows)
}
#[path = "circuit_map.rs"]
mod circuit_map;
fn steps(s: &SettingsState) -> SettingsView {
    let e = &s.bench.circuit;
    let mut rows = vec![];
    if e.mode == "Wiring" {
        rows.push(circuit_map::diagram(s))
    }
    for step in &e.draft.steps {
        let id = step.id.clone();
        let selected = id == e.selected;
        let mut line = vec![];
        if e.mode == "Wiring" && !selected {
            continue;
        }
        let label = format!(
            "{}{} · {}",
            if selected { "Edit " } else { "" },
            id,
            circuit_map::caption(s, &step.op)
        );
        line.push(press(&label, "inspect-operation", move |s| {
            edit(s).selected = id.clone()
        }));
        if !step.after.is_empty() {
            line.push(note(format!("after {}", step.after.join(", "))))
        }
        if e.draft.output == step.id {
            line.push(note("→ output"))
        }
        if let Some((gate, expected)) = &step.when {
            rows.push(note(format!("If {gate} is {expected}")));
            rows.push(Box::new(
                el("div", row(line))
                    .attr("style", "padding-left:20px;border-left:2px solid #7698ac"),
            ));
        } else {
            rows.push(row(line))
        }
        if selected {
            if let Op::Child(child) = &step.op {
                let child = child.clone();
                rows.push(press(
                    "Open child definition",
                    "open-child",
                    move |s| match s.bench.personal.library().workflow(&child).cloned() {
                        Ok(p) => {
                            let d = edit(s);
                            let mut parents = std::mem::take(&mut d.parents);
                            if let Ok(previous) = d.read() {
                                parents.push(previous)
                            }
                            *d = Editor::new(p);
                            d.parents = parents;
                        },
                        Err(reason) => s.bench.message = reason,
                    },
                ));
            }
            rows.push(row(vec![
                press("Use as output", "workflow-output", |s| {
                    let d = edit(s);
                    d.draft.output = d.selected.clone()
                }),
                press("Remove", "remove-step", |s| {
                    let d = edit(s);
                    d.draft.steps.retain(|v| v.id != d.selected);
                    if d.selected == d.draft.output {
                        d.draft.output = d
                            .draft
                            .steps
                            .last()
                            .map(|s| s.id.clone())
                            .unwrap_or_default()
                    }
                    d.selected = d.draft.output.clone();
                }),
            ]));
            if e.mode == "Wiring" {
                rows.push(wire(e, step))
            }
        }
    }
    stack(rows)
}
fn inspection(s: &SettingsState) -> SettingsView {
    let e = &s.bench.circuit;
    let (paused, traces) = s
        .bench
        .personal
        .desk(|d| (d.paused.as_ref().map(|r| r.trace.clone()), d.traces.clone()));
    let mut out = vec![
        title("Runs"),
        note("Sent commands may still need confirmation in their destination."),
    ];
    if let Some(t) = paused {
        out.push(note(format!(
            "Paused · {}",
            t.steps.last().map_or("Ready", String::as_str)
        )));
        out.push(row(vec![
            command_link("Next step", "circuit:step"),
            command_link("Resume", "circuit:resume"),
            command_link("Cancel", "circuit:cancel"),
        ]));
    }
    for t in traces {
        out.push(press(
            &format!("{} · {} · {}", t.programs[0].name, &t.id[..8], t.status),
            "inspect-run",
            move |s| {
                let d = edit(s);
                d.replay = Some(t.clone());
                d.cursor = 0;
            },
        ));
    }
    if let Some(t) = &e.replay {
        out.push(title("Replay · read only"));
        for p in &t.programs {
            out.push(note(format!("{} @ {} · {}", p.name, p.revision, p.id)))
        }
        let n = t.steps.len();
        out.push(row(vec![
            press("Previous", "trace-prev", |s| {
                let d = edit(s);
                d.cursor = d.cursor.saturating_sub(1)
            }),
            press("Next", "trace-next", move |s| {
                let d = edit(s);
                d.cursor = (d.cursor + 1).min(n.saturating_sub(1))
            }),
        ]));
        if let Some(step) = t.steps.get(e.cursor) {
            out.push(note(step))
        }
        out.push(note(&t.status));
    }
    stack(out)
}
pub(super) fn view(s: &SettingsState) -> SettingsView {
    let e = &s.bench.circuit;
    let mut out = vec![title("Workflows")];
    let mut menu = vec![press("New workflow", "workflow-new", |s| {
        *edit(s) = Editor::default()
    })];
    let library = s.bench.personal.library();
    for program in &library.workflows {
        let p = program.clone();
        menu.push(press(
            &format!("{} · r{}", library.workflow_label(&p), p.revision),
            "workflow-load",
            move |s| *edit(s) = Editor::new(p.clone()),
        ));
    }
    if !e.parents.is_empty() {
        menu.push(press("Return to parent", "parent-workflow", |s| {
            let d = edit(s);
            let mut parents = std::mem::take(&mut d.parents);
            if let Some(p) = parents.pop() {
                *d = Editor::new(p);
                d.parents = parents;
            }
        }));
    }
    out.push(row(menu));
    if e.mode == "Package" {
        out.push(note("Portable copy · linked children included. Review external commands before copying. Permissions stay here."));
        out.push(field("Workflow TOML", "Workflow TOML", |s| {
            &mut edit(s).toml
        }));
        let mut options = vec![press("Close package", "package-close", |s| {
            edit(s).mode = "List"
        })];
        match Package::review(e.toml.text()) {
            Err(error) => out.push(note(error)),
            Ok(pkg) => {
                let catalog = s.bench.personal.commands();
                for id in &pkg.requires {
                    out.push(note(format!(
                        "{id} · {}",
                        catalog.get(id).map_or("Unavailable", String::as_str)
                    )))
                }
                options.push(press("Copy to library", "package-copy", |s| {
                    let mut library = (*s.bench.personal.library()).clone();
                    let result = Package::review(edit(s).toml.text())
                        .and_then(|pkg| pkg.copy(&mut library))
                        .and_then(|p| {
                            s.bench.personal.change(|l| *l = library)?;
                            *edit(s) = Editor::new(p);
                            Ok(())
                        });
                    s.bench.message = result
                        .err()
                        .unwrap_or_else(|| "Copied as independent workflows".into());
                }));
            },
        }
        out.push(row(options));
        return stack(out);
    }
    out.push(press("Import package", "package-import", |s| {
        let d = edit(s);
        if d.switch("List").is_ok() {
            d.mode = "Package";
            d.toml = TextInput::new("");
        }
    }));
    let mut modes = vec![];
    for mode in ["List", "Wiring", "TOML"] {
        modes.push(press(mode, "workflow-mode", move |s| {
            s.bench.message = edit(s).switch(mode).err().unwrap_or_default()
        }));
    }
    out.push(row(modes));
    if e.mode == "TOML" {
        out.push(note(
            "Copy source to export. Paste a different definition to import a copy.",
        ));
        out.push(field("Workflow TOML", "Workflow TOML", |s| {
            &mut edit(s).toml
        }));
    } else {
        out.push(field("Workflow name", "workflow-name", |s| {
            &mut edit(s).name
        }));
        out.push(steps(s));
        out.push(operations(s));
    }
    let mut actions = vec![
        press("Activate", "workflow-save", |s| {
            s.bench.message = save(s, false)
                .err()
                .unwrap_or_else(|| "Workflow saved".into())
        }),
        press("Save copy", "workflow-copy", |s| {
            s.bench.message = save(s, true).err().unwrap_or_default()
        }),
    ];
    if e.draft.revision > 0 {
        actions.push(press("Export saved package", "package-export", |s| {
            let l = s.bench.personal.library();
            let d = edit(s);
            match d
                .switch("List")
                .and_then(|_| Package::export(&l, &d.draft.id))
            {
                Ok(text) => {
                    d.toml = TextInput::new(&text);
                    d.mode = "Package"
                },
                Err(reason) => s.bench.message = reason,
            }
        }));
        actions.push(command_link("Run saved", &e.draft.command()));
        actions.push(command_link(
            "Step through",
            &format!("circuit:start:{}", e.draft.id),
        ));
    }
    out.push(row(actions));
    out.push(inspection(s));
    stack(out)
}
