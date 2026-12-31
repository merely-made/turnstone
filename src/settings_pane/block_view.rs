#[cfg(not(target_arch="wasm32"))]
use super::super::{blocks::*, controls_ui::*,prose};
#[cfg(target_arch="wasm32")]
use super::{blocks::*, controls_ui::*};
use super::*;
use crate::controls::{query::*, *};

pub(super) fn header(s: &SettingsState) -> SettingsView {
    let b = &s.bench;
    let mut items = vec![title("Application settings")];
    if b.buttons.is_none() {
        items.push(field("Search settings", "settings-search", |s| {
            &mut s.bench.search
        }));
        let mut tools = vec![
            press(
                if b.advanced {
                    "Hide options"
                } else {
                    "Search options"
                },
                "search-options",
                |s| s.bench.advanced = !s.bench.advanced,
            ),
            press("Customize", "customize-controls", |s| buttons::start(s, "")),
        ];
        if b.active() {
            tools.insert(
                0,
                press("All sections", "clear-search", |s| s.bench.clear()),
            );
        }
        items.push(row(tools));
        let library = b.personal.library();
        let mut panes = vec![];
        for p in &library.panels {
            let id = p.id.clone();
            panes.push(Box::new(
                button(
                    &p.name,
                    move |s: &mut SettingsState, _: cambium::PointerClick| {
                        s.bench.clear();
                        s.bench.target = id.clone();
                        s.bench.panel = id.clone();
                    },
                )
                .attr("class", "shell-control pack-switch personal-action")
                .attr("data-panel", p.id.clone()),
            ) as SettingsView);
        }
        for q in &library.queries {
            let q = q.clone();
            panes.push(press(&q.name.clone(), &q.id.clone(), move |s| {
                s.bench.open(q.clone())
            }));
        }
        if !panes.is_empty() {
            items.push(row(panes));
        }
    }
    if let Some(err) = b.personal.error() {
        items.push(note(err));
    }
    if !b.message.is_empty() {
        items.push(note(b.message.clone()));
    }
    stack(items)
}
fn save_query(s: &mut SettingsState, new: bool) {
    let b = &mut s.bench;
    let mut q = b.current();
    if q.scope != Scope::Here {
        q.panel.clear();
    }
    if q.id.is_empty() || new {
        q.id = key();
    }
    b.change(|l| {
        if let Some(old) = l.queries.iter_mut().find(|x| x.id == q.id) {
            *old = q.clone();
        } else {
            l.queries.push(q.clone());
        }
    });
    if b.message.is_empty() {
        b.open(q);
    }
}
fn options(s: &SettingsState) -> SettingsView {
    let b = &s.bench;
    let q = b.current();
    let mut out = vec![];
    let mut scopes = vec![];
    for (scope, label) in [
        (Scope::Settings, "All settings"),
        (Scope::Here, "This pane"),
        (Scope::Library, "Settings, commands and blocks"),
    ] {
        let name = if q.scope == scope {
            format!("✓ {label}")
        } else {
            label.into()
        };
        scopes.push(press(&name, label, move |s| {
            s.bench.query.scope = scope;
            if !s.bench.panel.is_empty() {
                s.bench.query.panel = s.bench.panel.clone();
            }
        }));
    }
    out.push(row(scopes));
    if !b.advanced {
        if !q.id.is_empty() {
            let changed = if q.changed {
                " · Changed from defaults"
            } else {
                ""
            };
            out.push(note(format!("{}{changed}", q.name)));
        }
        return stack(out);
    }
    out.push(row(vec![
        press(
            if q.changed {
                "✓ Changed from defaults"
            } else {
                "Changed from defaults"
            },
            "changed",
            |s| s.bench.query.changed ^= true,
        ),
        press(&format!("Group: {:?}", q.order), "group-by", |s| {
            use Order::*;
            s.bench.query.order = match s.bench.query.order {
                Section => Name,
                Name => Provider,
                Provider => Subject,
                Subject => Scope,
                Scope => Section,
            };
        }),
        press(&format!("{:?}", q.display), "presentation", |s| {
            use Presentation::*;
            s.bench.query.display = match s.bench.query.display {
                Controls => Outline,
                Outline => Table,
                Table => Controls,
            };
        }),
    ]));
    out.push(note("Filter by section:, kind:, provider:, scope:, subject: or id:. Changed requires a known default."));
    out.push(field("Name a query or pane", "query-name", |s| {
        &mut s.bench.name
    }));
    let mut edits = vec![
        press("Save query", "save-query", |s| save_query(s, false)),
        press("New pane", "new-panel", |s| {
            let name = s.bench.name.text().trim().to_owned();
            if name.is_empty() {
                s.bench.message = "Name this pane".into();
                return;
            }
            let id = key();
            s.bench.change(|l| {
                l.panels.push(Panel {
                    id: id.clone(),
                    name,
                    blocks: vec![],
                })
            });
            if s.bench.message.is_empty() {
                s.bench.target = id;
            }
        }),
        press("Undo layout", "undo-personal", |s| {
            s.bench.message = s.bench.personal.undo().err().unwrap_or_default();
            refresh_query(s);
        }),
    ];
    if !q.id.is_empty() {
        edits.push(press("Save a copy", "copy-query", |s| save_query(s, true)));
        edits.push(press("Add query to pane", "place-query", |s| {
            s.bench.add(s.bench.query.id.clone())
        }));
        edits.push(press("Delete query", "delete-query", |s| {
            let id = s.bench.query.id.clone();
            s.bench.change(|l| {
                l.queries.retain(|q| q.id != id);
                for p in &mut l.panels {
                    p.blocks.retain(|b| b.source != id);
                }
            });
            if s.bench.message.is_empty() {
                s.bench.clear();
            }
        }));
    }
    out.push(row(edits));
    let mut targets = vec![];
    for p in &b.personal.library().panels {
        let id = p.id.clone();
        targets.push(press(
            &format!(
                "{}Add to {}",
                if b.target == id { "✓ " } else { "" },
                p.name
            ),
            &p.id,
            move |s| s.bench.target = id.clone(),
        ));
    }
    if !targets.is_empty() {
        out.push(row(targets));
    }
    if !q.excluded.is_empty() {
        out.push(press("Clear exclusions", "clear-excluded", |s| {
            let id = s.bench.query.id.clone();
            s.bench.change(|l| {
                if let Some(q) = l.queries.iter_mut().find(|q| q.id == id) {
                    q.excluded.clear();
                }
            });
            refresh_query(s);
        }));
    }
    stack(out)
}
fn refresh_query(s: &mut SettingsState) {
    if let Some(q) = s
        .bench
        .personal
        .library()
        .queries
        .iter()
        .find(|q| q.id == s.bench.query.id)
    {
        s.bench.query = q.clone();
    }
}
#[cfg(not(target_arch="wasm32"))]
fn form(s: &SettingsState, id: &str) -> SettingsView {
    match id {
        "form:engines" => pack_controls::view(s),
        "form:access" => let_in_controls::view(s),
        "form:packs" => command_pack_controls::view(s),
        "form:projects" => mod_project_controls::view(s),
        "form:storage" => site_data_controls::view(s),
        "form:network" => network_controls::view(s),
        "form:filters" => filter_list_controls::view(s),
        "form:sites" => site_controls::view(s),
        _ => note("Source unavailable"),
    }
}
#[cfg(not(target_arch="wasm32"))]
fn control(s: &SettingsState, e: &Entry, instance: &str) -> SettingsView {
    let Some(key) = row_key(s, e, instance) else {
        return note("Source unavailable");
    };
    let Some(row) = s.rows.get(&key) else {
        return note("Loading setting…");
    };
    let id = key.0.clone();
    Box::new(
        el::<_, SettingsState, ()>(
            "div",
            cambium::setting_row_managed(
                &row.session,
                e.label.clone(),
                move |s: &mut SettingsState, event| row_commands::row_event(s, &key, event),
            ),
        )
        .attr("class", "settings-owned-row")
        .attr("data-setting-instance", id),
    )
}
fn show(s: &SettingsState, e: &Entry, entries: &[Entry], instance: &str) -> SettingsView {
    match e.kind.as_str() {
        "setting" => control(s, e, instance),
        "section" => form(s, &e.id),
        "block" => stack(
            entries
                .iter()
                .filter(|x| x.kind == "setting" && x.section == e.section)
                .map(|x| control(s, x, instance))
                .collect(),
        ),
        "command" => command_link(&e.label, e.id.trim_start_matches("command:")),
        "button" => row(s
            .bench
            .personal
            .library()
            .definitions
            .get(&e.id)
            .into_iter()
            .flat_map(|g| g.members.iter().map(|m| command_link(&m.label, &m.binding.command)))
            .collect()),
        _ => note("Unavailable source"),
    }
}
fn alter(s: &mut SettingsState, q: &str, id: &str, pin: bool) {
    s.bench.change(|lib| {
        if let Some(query) = lib.queries.iter_mut().find(|v| v.id == q) {
            if pin {
                query.toggle_pin(id);
            } else {
                query.toggle_exclusion(id);
            }
        }
    });
    refresh_query(s);
}
fn item(
    s: &SettingsState,
    q: &Query,
    e: &Entry,
    entries: &[Entry],
    instance: &str,
) -> SettingsView {
    let mut out = vec![];
    if !e.here && e.kind == "setting" {
        out.push(note(format!("Hidden in {} · {}", e.section, e.provider)));
    }
    if q.display == Presentation::Table {
        out.push(note(format!(
            "{} · {} · {} · {}",
            e.subject, e.provider, e.scope, e.kind
        )));
    }
    if q.display != Presentation::Outline && e.kind != "block" {
        out.push(show(s, e, entries, instance));
    }
    let home = e.section.clone();
    let mut actions = vec![press(
        if q.display == Presentation::Outline || e.kind == "block" {
            &e.label
        } else {
            "Source"
        },
        "home",
        move |s| {
            s.bench.clear();
            s.bench.home = Some(home.clone());
        },
    )];
    if s.bench.advanced {
        for p in s
            .bench
            .personal
            .library()
            .panels
            .iter()
            .filter(|p| e.panels.contains(&p.id))
        {
            let id = p.id.clone();
            actions.push(press(&format!("In {}", p.name), "occurrence", move |s| {
                s.bench.clear();
                s.bench.panel = id.clone();
                s.bench.target = id.clone();
            }));
        }
    }
    if s.bench.advanced || !q.id.is_empty() {
        let id = e.id.clone();
        actions.push(Box::new(
            button(
                "Add to pane",
                move |s: &mut SettingsState, _: cambium::PointerClick| s.bench.add(id.clone()),
            )
            .attr("class", "shell-control pack-switch personal-action")
            .attr("data-grip", e.id.clone())
            .attr("data-action", "add-result")
            .attr("title", "Click to add, or drag to a pane heading"),
        ));
        if !q.id.is_empty() {
            let (id, k) = (e.id.clone(), q.id.clone());
            actions.push(press(
                if q.pins.contains(&id) { "Unpin" } else { "Pin" },
                "pin-result",
                move |s| alter(s, &k, &id, true),
            ));
            let (id, k) = (e.id.clone(), q.id.clone());
            actions.push(press("Exclude", "exclude-result", move |s| {
                alter(s, &k, &id, false)
            }));
        }
    }
    out.push(row(actions));
    Box::new(el::<_, SettingsState, ()>("div", out).attr("data-result", e.id.clone()))
}
fn matches(s: &SettingsState, q: &Query, entries: &[Entry], instance: &str) -> SettingsView {
    if q.scope == Scope::Here
        && !q.panel.is_empty()
        && !s
            .bench
            .personal
            .library()
            .panels
            .iter()
            .any(|p| p.id == q.panel)
    {
        return note("Source pane unavailable");
    }
    let mut ids = results(s, q, entries, instance);
    for e in entries.iter().filter(|e| {
        e.kind == "setting"
            && s.bench
                .expanded
                .contains(&format!("{instance}:{}", e.section))
    }) {
        if !ids.contains(&e.id) && !q.excluded.contains(&e.id) {
            if let Some(at) = ids.iter().rposition(|id| {
                entries
                    .iter()
                    .any(|x| x.id == *id && x.section == e.section)
            }) {
                ids.insert(at + 1, e.id.clone());
            }
        }
    }
    let mut rows = Vec::new();
    let mut last = String::new();
    for id in ids {
        let Some(e) = entries.iter().find(|e| e.id == id) else {
            continue;
        };
        let heading = e.group(q.order);
        if last != heading {
            last = heading.to_owned();
            let mut group = vec![title(heading)];
            if e.kind == "setting" && q.order == Order::Section {
                let key = format!("{instance}:{}", e.section);
                group.push(press(
                    if s.bench.expanded.contains(&key) {
                        "Matches only"
                    } else {
                        "Whole section"
                    },
                    "context",
                    move |s| {
                        if !s.bench.expanded.remove(&key) {
                            s.bench.expanded.insert(key.clone());
                        }
                    },
                ));
                let block = format!("block:{}", e.section);
                if s.bench.advanced {
                    group.push(press("Add section", "place-section", move |s| {
                        s.bench.add(block.clone())
                    }));
                }
            }
            rows.push((format!("heading:{id}"), row(group)));
            #[cfg(not(target_arch="wasm32"))]
            if !cfg!(target_arch="wasm32") && heading == "Omnibar" {
                rows.push((format!("omnibar-help:{id}"),note("Choose where Enter sends plain text. The search provider handles web searches.")));
            }
        }
        rows.push((id, item(s, q, e, entries, instance)));
    }
    if rows.is_empty() {
        return note(if entries.is_empty() {
            "Settings source unavailable"
        } else {
            "No matches"
        });
    }
    Box::new(el::<_, SettingsState, ()>("div", Keyed::new(rows)))
}
fn panel(s: &SettingsState, p: &Panel, l: &Library, entries: &[Entry]) -> SettingsView {
    let mut out = vec![
        title(&p.name),
        press(
            if s.bench.editing_panel {
                "Done"
            } else {
                "Edit pane"
            },
            "edit-panel",
            |s| s.bench.editing_panel ^= true,
        ),
    ];
    if s.bench.editing_panel || p.blocks.is_empty() {
        out.push(row(vec![
            press("Add controls", "add-controls", |s| {
                s.bench.clear();
                s.bench.advanced = true;
            }),
            press("Undo layout", "undo-layout", |s| {
                s.bench.message = s.bench.personal.undo().err().unwrap_or_default()
            }),
            press("Delete pane", "delete-pane", |s| {
                let id = s.bench.panel.clone();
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
        if s.bench.editing_panel {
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
        rows.push((place.id.clone(), Box::new(el("div",content).attr("data-placement",place.id.clone())) as SettingsView));
    }
    out.push(Box::new(el::<_, SettingsState, ()>(
        "div",
        Keyed::new(rows),
    )));
    stack(out)
}
pub(super) fn body(s: &SettingsState) -> SettingsView {
    let b = &s.bench;
    if let Some(draft) = &b.buttons {
        return buttons::view(s, draft);
    }
    let entries = index(s);
    if let Some(name) = &b.home
        && b.search.text().is_empty()
        && !b.advanced
    {
        let mut items = vec![title(name)];
        for e in entries
            .iter()
            .filter(|e| e.section == *name && e.kind != "block")
        {
            if !e.here && e.kind == "setting" {
                items.push(note("Hidden in this layout"));
            }
            items.push(show(s, e, &entries, ""));
        }
        return stack(items);
    }
    let lib = b.personal.library();
    if let Some(p) = lib.panels.iter().find(|p| p.id == b.panel)
        && b.search.text().is_empty()
        && !b.advanced
    {
        return panel(s, p, &lib, &entries);
    }
    stack(vec![options(s), matches(s, &b.current(), &entries, "")])
}
