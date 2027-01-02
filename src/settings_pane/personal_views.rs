fn panel(
    s: &SettingsState,
    p: &Panel,
    l: &Library,
    entries: &[Entry],
    dedicated: bool,
) -> SettingsView {
    let edit_id = p.id.clone();
    let adding = p.id.clone();
    let editing = if dedicated {
        s.bench.editing_view == p.id
    } else {
        s.bench.editing_panel
    };
    let delete_id = p.id.clone();
    let mut out = vec![
        title(&p.name),
        press(
            if editing { "Done" } else { "Edit pane" },
            "edit-panel",
            move |s| {
                if dedicated {
                    s.bench.editing_view = if editing {
                        String::new()
                    } else {
                        edit_id.clone()
                    }
                } else {
                    s.bench.editing_panel ^= true
                }
            },
        ),
    ];
    if editing || p.blocks.is_empty() {
        out.push(row(vec![
            press("Add controls", "add-controls", move |s| {
                s.bench.target = adding.clone();
                if dedicated {
                    s.bench.adding_view = adding.clone();
                }
                s.bench.clear();
                s.bench.advanced = true;
            }),
            press("Undo layout", "undo-layout", |s| {
                s.bench.message = s.bench.personal.undo().err().unwrap_or_default()
            }),
            press("Delete pane", "delete-pane", move |s| {
                let id = delete_id.clone();
                s.bench.change(|l| l.panels.retain(|p| p.id != id));
                if s.bench.message.is_empty() {
                    s.bench.clear();
                }
            }),
        ]));
    }
    let mut rows = vec![];
    for place in &p.blocks {
        let q = l.queries.iter().find(|q| q.id == place.source);
        let entry = entries.iter().find(|e| e.id == place.source);
        let name = if place.title.is_empty() {
            q.map(|q| &q.name)
                .or_else(|| entry.map(|e| &e.label))
                .map_or("Unavailable source", String::as_str)
        } else {
            &place.title
        };
        let id = place.id.clone();
        let folded = s.bench.folded.contains(&id);
        let mut tools = vec![press(
            if folded { "Expand" } else { "Fold" },
            "toggle-section",
            move |s| {
                if !s.bench.folded.remove(&id) {
                    s.bench.folded.insert(id.clone());
                }
            },
        )];
        if editing {
            tools.push(prose::start(place));
            for action in ["Up", "Down", "Duplicate", "Remove"] {
                let id = place.id.clone();
                tools.push(press(action, action, move |s| {
                    s.bench.change(|l| {
                        for p in &mut l.panels {
                            let Some(i) = p.blocks.iter().position(|v| v.id == id) else {
                                continue;
                            };
                            match action {
                                "Up" if i > 0 => p.blocks.swap(i, i - 1),
                                "Down" if i + 1 < p.blocks.len() => p.blocks.swap(i, i + 1),
                                "Duplicate" => {
                                    let mut copy = p.blocks[i].clone();
                                    copy.id = key();
                                    p.blocks.insert(i + 1, copy);
                                },
                                "Remove" => {
                                    p.blocks.remove(i);
                                },
                                _ => {},
                            }
                        }
                    });
                }));
            }
        }
        let mut content = vec![row(vec![title(name), row(tools)])];
        content.extend(prose::view(s, place, folded));
        if !folded {
            content.push(if let Some(q) = q {
                matches(s, q, entries, &place.id)
            } else if let Some(e) = entry {
                show(s, e, entries, &place.id)
            } else {
                note("Source unavailable")
            });
        }
        rows.push((
            place.id.clone(),
            Box::new(el("div", content).attr("data-placement", place.id.clone())) as SettingsView,
        ));
    }
    out.push(Box::new(el::<_, SettingsState, ()>(
        "div",
        Keyed::new(rows),
    )));
    stack(out)
}

pub(super) fn dedicated(s: &SettingsState, role: places::Role) -> SettingsView {
    use places::*;
    let library = s.bench.personal.library();
    let mut rows = vec![];
    if !s.bench.message.is_empty() {
        rows.push(note(&s.bench.message))
    }
    match role {
        Role::Builtin(WORKFLOWS) => rows.push(workflow_ui::view(s)),
        Role::Builtin(PICKER) => {
            rows.push(title("Personal panes"));
            for (view, name) in library.views() {
                #[cfg(target_arch = "wasm32")]
                if !s.bench.personal.commands().contains_key(&view.command("open")) {
                    continue;
                }
                let pinned = library.rail.contains(view.key().as_ref());
                rows.push(title(name));
                rows.push(row(vec![
                    command_link("Open", &view.command("open")),
                    command_link("Open beside", &view.command("beside")),
                    command_link("Open in new window", &view.command("window")),
                    press(
                        if pinned {
                            "Unpin from rail"
                        } else {
                            "Pin to rail"
                        },
                        "pin-view",
                        move |s| {
                            s.bench.change(|l| {
                                let k = view.key().into_owned();
                                if pinned {
                                    l.rail.remove(&k);
                                } else {
                                    l.rail.insert(k);
                                }
                            })
                        },
                    ),
                ]));
            }
        },
        Role::Personal(id) => {
            let id = id.to_string();
            let entries = index(s);
            if let Some(p) = library.panels.iter().find(|p| p.id == id) {
                if s.bench.adding_view == p.id {
                    rows.push(title(format!("Add controls to {}", p.name)));
                    rows.push(press("Back to pane", "finish-adding", |s| {
                        s.bench.adding_view.clear();
                        s.bench.clear();
                    }));
                    rows.push(field("Search settings", "settings-search", |s| {
                        &mut s.bench.search
                    }));
                    rows.push(options(s));
                    rows.push(matches(s, &s.bench.current(), &entries, &p.id));
                } else {
                    rows.push(panel(s, p, &library, &entries, true))
                }
            } else if let Some(q) = library.queries.iter().find(|q| q.id == id) {
                rows.push(title(&q.name));
                rows.push(matches(s, q, &entries, &q.id))
            } else {
                rows.push(note(
                    "Pane unavailable. Restore its definition or open another pane.",
                ))
            }
        },
        _ => {},
    }
    stack(rows)
}
