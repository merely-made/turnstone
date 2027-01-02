//! Metadata describes sources, never copies a field value or a document.
use super::*;
use crate::controls::query::*;
use controls_ui::{note, press, row, stack, title};

pub(super) fn refresh(b: &mut Bench) {
    if let Some(q) = b
        .personal
        .library()
        .queries
        .iter()
        .find(|q| q.id == b.query.id)
    {
        b.query = q.clone();
    }
}

pub(super) fn index(p: &TreePage) -> Vec<Entry> {
    let mut out = vec![];
    let lib = p.bench.personal.library();
    let display = p.shared.map_display.changes();
    let options = p.bench.personal.location();
    for (section, id, label, description, changed) in [
        (
            "Omnibar",
            "location.titles",
            "Match page titles",
            "address bar location suggestions search names",
            !options.titles,
        ),
        (
            "Omnibar",
            "location.compact",
            "Suggestion count",
            "address bar location list results",
            options.compact,
        ),
        (
            "Map",
            "map.choice",
            "Detail for this Map",
            "icons distance simplify adaptive full",
            display.0,
        ),
        (
            "Map",
            "map.default",
            "Default detail",
            "icons distance simplify adaptive full",
            display.1,
        ),
    ] {
        out.push(Entry {
            id: id.into(),
            label: label.into(),
            description: description.into(),
            section: section.into(),
            subject: "Browser".into(),
            provider: "Turnstone".into(),
            scope: if id == "map.choice" { "Map" } else { "Device" }.into(),
            kind: "setting".into(),
            changed: Some(changed),
            available: true,
            here: true,
            rank: out.len() as u32,
            ..Default::default()
        });
    }
    for (id, label, description, admit) in [
        (
            "packs",
            "Command packs",
            "scripts Lua grants permissions revoke",
            true,
        ),
        (
            "projects",
            "Mod projects",
            "extensions commands personal scripts edit source",
            true,
        ),
        (
            "reader",
            "Reading",
            "page zoom scale dial reset size",
            p.bench.personal.commands().contains_key("pane:zoom-dial"),
        ),
        (
            "notebook",
            "Knot notebook",
            "local site data storage notes clips citations pin",
            p.bench.personal.commands().contains_key("knot:open"),
        ),
        (
            "connections",
            "Connections",
            "network sharing peers places communication",
            p.product.is_some(),
        ),
        (
            "theme",
            "Appearance",
            "theme mode color tabard custom JSON",
            p.shared.appearance.borrow().controls().is_some(),
        ),
        (
            "minimum",
            "Pane sizes",
            "layout width height split constraints",
            p.product
                .as_ref()
                .and_then(|x| x.project.as_ref())
                .is_some(),
        ),
        (
            "physics",
            "Layout physics",
            "map simulation dynamics forces motion",
            !p.resident_mere_shown(),
        ),
        (
            "backdrop",
            "Backdrop",
            "map canvas background",
            p.product.is_some(),
        ),
        (
            "presentation",
            "Presentation",
            "map labels styles display",
            true,
        ),
        (
            "nodes",
            "Node presentation",
            "map appearance labels display",
            true,
        ),
    ] {
        if admit {
            out.push(Entry {
                id: format!("form:{id}"),
                label: label.into(),
                description: description.into(),
                section: label.into(),
                subject: "Workspace".into(),
                provider: "Turnstone".into(),
                scope: "Workspace".into(),
                kind: "section".into(),
                available: true,
                here: true,
                rank: out.len() as u32,
                ..Default::default()
            });
        }
    }
    for e in &mut out {
        e.here = !lib.hidden.contains(&e.id);
    }
    out.sort_by_key(|e| {
        lib.order
            .iter()
            .position(|id| *id == format!("Settings:{}", e.id))
            .unwrap_or(usize::MAX)
    });
    for (i, e) in out.iter_mut().enumerate() {
        e.rank = i as u32;
    }
    for section in ["Map", "Omnibar"] {
        out.push(Entry {
            id: format!("block:{section}"),
            label: section.into(),
            section: section.into(),
            kind: "block".into(),
            available: true,
            here: true,
            ..Default::default()
        });
    }
    for (id, label) in p.bench.personal.commands() {
        out.push(Entry {
            id: format!("command:{id}"),
            label,
            section: "Commands".into(),
            kind: "command".into(),
            available: true,
            ..Default::default()
        });
    }
    for (id, g) in &lib.definitions {
        out.push(Entry {
            id: id.clone(),
            label: g.name.clone(),
            section: "Buttons".into(),
            kind: "button".into(),
            available: true,
            ..Default::default()
        });
    }
    // Use the desktop headings and synonyms without inventing live controls.
    for (key, title, terms) in turnstone::controls::query::FORMS {
        let why = match key {
            "network" => "The host browser and operating system manage proxies and downloads.",
            "storage" => "Use the host browser's site data settings for cookies and storage.",
            "engines" => "The host browser chooses its rendering engine. Use desktop Turnstone to route pages to another engine.",
            "filters" => "Use desktop Turnstone to manage filter lists. This browser manages its own content blocking.",
            "sites" => "Use this browser's site permissions to change access for a website.",
            "access" => "Desktop Turnstone manages device access. This browser prompts for its own permissions.",
            _ => continue, // Command packs and Mod projects have working web forms.
        };
        out.push(Entry {
            id: format!("desktop:{key}"),
            label: title.into(),
            section: title.into(),
            description: why.into(),
            subject: terms.into(),
            provider: "Turnstone desktop".into(),
            scope: "Desktop only".into(),
            kind: "explanation".into(),
            rank: out.len() as u32,
            ..Default::default()
        });
    }
    bench::locate(&mut out, &lib);
    out
}

pub(super) fn results(p: &TreePage, q: &Query, entries: &[Entry], instance: &str) -> Vec<String> {
    let mut ids: Vec<_> = q
        .select(entries)
        .into_iter()
        .map(|e| e.id.clone())
        .collect();
    let mut previous = p.bench.previous.borrow_mut();
    let old = previous.entry(format!("{}:{instance}", q.id)).or_default();
    stabilize(&mut ids, old, |id| {
        entries.iter().any(|e| e.id == id && q.in_scope(e))
            && p.bench.focused == Some(format!("{instance}:{id}"))
    });
    old.clone_from(&ids);
    ids
}

pub(super) fn control(p: &TreePage, e: &Entry, instance: &str) -> Child {
    let options = p.bench.personal.location();
    let mut controls = vec![note(&e.label)];
    match e.id.as_str() {
        "location.titles" => controls.push(press(
            if options.titles {
                "Titles and addresses"
            } else {
                "Addresses only"
            },
            "location-titles",
            |p| {
                p.bench.message = p
                    .bench
                    .personal
                    .edit_location(|o| o.titles ^= true)
                    .err()
                    .unwrap_or_default();
            },
        )),
        "location.compact" => controls.push(press(
            &format!("{} suggestions", options.limit()),
            "location-limit",
            |p| {
                p.bench.message = p
                    .bench
                    .personal
                    .edit_location(|o| o.compact ^= true)
                    .err()
                    .unwrap_or_default();
            },
        )),
        "map.default" | "map.choice" => {
            let mut buttons = vec![];
            p.shared.map_display.append_controls(&mut buttons);
            let default = buttons.split_off(3);
            controls.extend(if e.id == "map.default" {
                default
            } else {
                buttons
            });
        },
        _ => return note("Source unavailable"),
    }
    Box::new(el("div", row(controls)).attr("data-setting-instance", format!("{instance}:{}", e.id)))
}

pub(super) fn form(p: &TreePage, id: &str) -> Child {
    match id {
        "form:packs" | "form:projects" => projects(p, id == "form:packs"),
        "form:reader" => stack(vec![
            reading::zoom::docked(p),
            press("Open zoom beside", "place-zoom", |p| {
                p.invoke_control(
                    &crate::controls::places::Role::Builtin(crate::controls::places::DIAL)
                        .command("beside"),
                );
            }),
        ]),
        "form:notebook" => notebook::settings(p),
        "form:connections" => comms_pane::section(p),
        "form:theme" => appearance::view(p).unwrap_or_else(|| note("Appearance unavailable")),
        "form:minimum" => p
            .product
            .as_ref()
            .and_then(|x| x.project.as_ref())
            .map(|project| {
                turnstone::panes::minimums::view(project.minimum_controls(), stage::set_minimum)
            })
            .unwrap_or_else(|| note("Layout unavailable")),
        "form:physics" if !p.resident_mere_shown() => physics::section(p),
        "form:backdrop" if p.product.is_some() => backdrop::control(p),
        "form:presentation" => presentation::section(p),
        "form:nodes" => node_presentation::section(p),
        _ => note("Source unavailable"),
    }
}

fn projects(p: &TreePage, permissions: bool) -> Child {
    let mut items = vec![note(
        "Personal Lua commands stored in this browser profile.",
    )];
    if !permissions {
        items.push(press("Open Lua file", "open-lua", |p| files::script(p,None)));
        items.push(press("New Lua command", "new-script", |p| {
            buttons::definition(p, None)
        }));
    }
    let scripts = p.bench.personal.scripts();
    if scripts.is_empty() {
        items.push(note("No personal commands yet."));
    }
    for script in scripts {
        let name = script.name.clone();
        let id = script.id.clone();
        items.push(title(name.clone()));
        items.push(note(id.clone()));
        let mut actions = vec![press(&format!("Edit {name}"), "edit-command", move |p| {
            buttons::definition(p, Some(&id));
        })];
        if !permissions {
            let export = script.clone();
            actions.push(press(&format!("Export Lua: {name}"),"export-lua",move |p| files::script(p,Some((&export,false)))));
            if let Some(label) = files::label(p,script.id.clone()) {
                let target = script.clone();
                actions.push(press(&label,"save-lua", move |p| files::script(p,Some((&target,true)))));
            }
        }
        if permissions {
            if script.grants.trim().is_empty() {
                items.push(note("No commands granted."));
            } else {
                items.push(note(format!("Allowed: {}", script.grants)));
                actions.push(press(
                    &format!("Revoke grants for {name}"),
                    "revoke-command",
                    move |p| {
                        let mut next = script.clone();
                        next.grants.clear();
                        let owner = &p.bench.personal;
                        p.bench.message = owner
                            .apply_button((*owner.library()).clone(), Some(next), Some(&script))
                            .err()
                            .unwrap_or_default();
                    },
                ));
            }
        }
        items.push(row(actions));
    }
    stack(items)
}

pub(super) fn overview(p: &TreePage) -> Child {
    let editing = p.personal.editing_layout;
    let mut tools = vec![press(
        if editing { "Done" } else { "Edit layout" },
        "layout",
        |p| p.personal.editing_layout ^= true,
    )];
    if editing {
        tools.push(press("Restore layout", "restore", |p| {
            p.bench.change(|l| {
                l.order.retain(|v| !v.starts_with("Settings:"));
                l.hidden.clear();
            })
        }));
        tools.push(press("Undo layout", "undo", |p| {
            p.bench.message = p.bench.personal.undo().err().unwrap_or_default()
        }));
    }
    let mut items = vec![row(tools)];
    let entries = index(p)
        .into_iter()
        .filter(|e| matches!(e.kind.as_str(), "setting" | "section"))
        .collect::<Vec<_>>();
    let mut heading = String::new();
    for (i, e) in entries.iter().enumerate() {
        if editing {
            let id = e.id.clone();
            let mut tools = vec![
                note(&e.label),
                press(
                    if e.here { "Hide" } else { "Show" },
                    "visibility",
                    move |p| {
                        p.bench.change(|l| {
                            if !l.hidden.remove(&id) {
                                l.hidden.insert(id.clone());
                            }
                        })
                    },
                ),
            ];
            for (label, j) in [
                ("Up", i.saturating_sub(1)),
                ("Down", (i + 1).min(entries.len() - 1)),
            ] {
                if i == j {
                    continue;
                }
                let mut ids = entries
                    .iter()
                    .map(|e| format!("Settings:{}", e.id))
                    .collect::<Vec<_>>();
                ids.swap(i, j);
                tools.push(press(label, "move", move |p| {
                    p.bench.change(|l| {
                        l.order.retain(|v| !v.starts_with("Settings:"));
                        l.order.extend(ids.iter().cloned());
                    })
                }));
            }
            items.push(row(tools));
        } else if e.here {
            if e.kind == "setting" {
                if heading != e.section {
                    heading = e.section.clone();
                    items.push(title(&heading));
                }
                items.push(control(p, e, "home"));
            } else if matches!(e.id.as_str(), "form:theme" | "form:minimum") {
                items.push(form(p, &e.id));
            } else {
                // Detail editors can contain dozens of fields. Keep them
                // inline when requested, without mounting every form at home.
                let id = e.id.clone();
                let open = p.bench.expanded.contains(&id);
                items.push(Box::new(cambium::disclosure_trigger(
                    e.label.clone(),
                    open,
                    move |p: &mut TreePage| {
                        if !p.bench.expanded.remove(&id) {
                            p.bench.expanded.insert(id.clone());
                        }
                    },
                )));
                if open {
                    items.push(form(p, &e.id));
                }
            }
        }
    }
    stack(items)
}
