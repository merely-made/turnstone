use super::*;
use chirograph::document::Target;
use graphshell_host::coop::{
    self,
    parts::{Action, Anchor, Approval, Mode, Person, Relation, Selection},
};

fn person(p: Person) -> String {
    coop::hex(&p)
}
fn toggle(label: &str, enabled: bool) -> String {
    format!("{} {label}", if enabled { "Remove" } else { "Allow" })
}

struct Actions<S> {
    get: AccessMut<S>,
    context: ReadContext<S>,
    graph: Option<SessionId>,
    generation: Uuid,
}
impl<S: 'static> Actions<S> {
    fn run(
        &self,
        label: impl Into<String>,
        action: impl Fn(&mut Panel) -> Result<(), String> + 'static,
    ) -> Child<S> {
        let Self {
            get,
            context,
            graph,
            generation,
        } = *self;
        Box::new(button(label, move |state: &mut S, _| {
            let now = context(state);
            let Some(panel) = get(state) else { return };
            if now.busy
                || panel.busy()
                || panel.action_generation != generation
                || panel.update.data.as_ref().map(|d| d.graph) != graph
                || (!panel.guest && graph.is_some() && now.attached != graph)
            {
                panel.update.status = "This graph changed. Review again.".into();
                return;
            }
            if let Err(e) = action(panel) {
                panel.update.status = e
            }
            panel.documents.redraw_local();
        }))
    }
}

fn line<S: 'static>(out: &mut Vec<Child<S>>, text: impl Into<String>) {
    out.push(Box::new(el("p", text.into())))
}
mod paging;
mod targets;
use targets::{show_part, subject};
pub(super) fn controls<S: 'static>(
    out: &mut Vec<Child<S>>,
    panel: &Panel,
    get: AccessMut<S>,
    context: ReadContext<S>,
) {
    if !panel.documents.current() {
        return;
    }
    let data = panel.update.data.as_ref();
    let ui = Actions {
        get,
        context,
        graph: data.map(|d| d.graph),
        generation: panel.action_generation,
    };
    if panel.pending_clip() {
        out.push(ui.run(
            "Cancel pending clip · keep private",
            Panel::cancel_pending_clip,
        ));
    }
    offline::render(out, panel, &ui, get);
    let Some(data) = data else { return };
    let Some(view) = data.parts.as_ref() else {
        return;
    };
    let graph = data.graph;
    if panel.guest {
        line(
            out,
            "Share this admitted identity with a browser on this device. Its actions are attributed to you. Disconnect here to end access.",
        );
        out.push(ui.run("Open scoped browser access", move |panel| {
            panel.send(Command::Browser(graph, Some(false)));
            Ok(())
        }));
    } else {
        line(
            out,
            "Invite a separate browser identity on this device. Grant permissions below after it joins. Copies already exported cannot be recalled.",
        );
        for (label, editor) in [
            ("Invite browser reader", false),
            ("Invite browser editor", true),
        ] {
            out.push(ui.run(label, move |panel| {
                panel.send(Command::Browser(graph, Some(editor)));
                Ok(())
            }));
        }
    }
    if !panel.inputs[8].text().is_empty() {
        out.push(field(
            8,
            "Private invite fragment · paste into the Graphshell browser",
            get,
        ));
    }
    out.push(ui.run(
        if panel.guest {
            "End browser access"
        } else {
            "End all browser invitations"
        },
        move |panel| {
            panel.send(Command::Browser(graph, None));
            Ok(())
        },
    ));
    if !panel.guest {
        for member in &view.participants {
            let who = member.person;
            let original = member.permissions;
            line(
                out,
                format!(
                    "{} · {}",
                    if member.editor { "Editor" } else { "Reader" },
                    person(who)
                ),
            );
            let mut add = |label: &str, enabled: bool, next| {
                out.push(ui.run(toggle(label, enabled), move |panel| {
                    panel.send(Command::Member(graph, who, Some(next)));
                    Ok(())
                }))
            };
            use coop::parts::Permissions as P;
            add(
                "Point",
                original.point,
                P {
                    point: !original.point,
                    ..original
                },
            );
            add(
                "Retain",
                original.retain,
                P {
                    retain: !original.retain,
                    ..original
                },
            );
            add(
                "Export",
                original.export,
                P {
                    export: !original.export,
                    ..original
                },
            );
            if member.editor {
                add(
                    "Contribute",
                    original.contribute,
                    P {
                        contribute: !original.contribute,
                        ..original
                    },
                );
                add(
                    "Annotate",
                    original.annotate,
                    P {
                        annotate: !original.annotate,
                        ..original
                    },
                );
                add(
                    "Arrange",
                    original.arrange,
                    P {
                        arrange: !original.arrange,
                        ..original
                    },
                );
            }
            out.push(ui.run("End access for this guest", move |panel| {
                panel.send(Command::Member(graph, who, None));
                Ok(())
            }));
        }
    }
    if view.permissions.contribute {
        if let Some(draft) = &panel.documents.draft {
            let publication = draft.publication();
            let terms = publication.terms;
            let selection = &publication.selection;
            line(
                out,
                format!(
                    "Review · {} · {} parts · {} assets",
                    selection.credit,
                    selection.reading.parts.len(),
                    selection.assets.len()
                ),
            );
            line(
                out,
                format!(
                    "Collection {} · contributor {} · required host {}",
                    graph.as_uuid(),
                    person(view.actor),
                    person(view.owner)
                ),
            );
            line(
                out,
                match terms.mode {
                    Mode::Live => {
                        "Live · served while connected, through the host. Only the reviewed revision is shared."
                    },
                    Mode::Deposit => {
                        "Deposit · the host keeps a readable copy. Exports cannot be recalled."
                    },
                },
            );
            out.push(ui.run(
                if terms.mode == Mode::Deposit {
                    "Switch to live"
                } else {
                    "Deposit a copy"
                },
                move |panel| {
                    panel.revise(|p| {
                        p.terms.mode = if terms.mode == Mode::Live {
                            Mode::Deposit
                        } else {
                            Mode::Live
                        }
                    })
                },
            ));
            out.push(ui.run(toggle("pointing", terms.point), move |panel| {
                panel.revise(|p| p.terms.point = !terms.point)
            }));
            out.push(ui.run(toggle("retention", terms.retain), move |panel| {
                panel.revise(|p| p.terms.retain = !terms.retain)
            }));
            out.push(ui.run(toggle("export", terms.export), move |panel| {
                panel.revise(|p| p.terms.export = !terms.export)
            }));
            for m in &view.participants {
                let who = m.person;
                if who == view.actor {
                    continue;
                }
                let included = publication.audience.contains(&who);
                out.push(ui.run(
                    format!(
                        "{} {}",
                        if included { "Exclude" } else { "Include" },
                        person(who)
                    ),
                    move |panel| {
                        panel.revise(|p| {
                            if included {
                                p.audience.remove(&who);
                            } else {
                                p.audience.insert(who);
                            }
                        })
                    },
                ));
            }
            line(
                out,
                format!(
                    "Audience: {}",
                    publication
                        .audience
                        .iter()
                        .copied()
                        .map(person)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
            for p in &selection.reading.parts {
                show_part(out, selection, p)
            }
            for edge in &selection.reading.edges {
                line(out, format!("{}: {} → {}", edge.kind, edge.from, edge.to));
            }
            line(
                out,
                format!(
                    "Attached metadata and links: {}",
                    serde_json::to_string(&selection.reading).unwrap_or_default()
                ),
            );
            out.push(ui.run("Confirm contribution", Panel::confirm));
            out.push(ui.run("Cancel · keep private", |panel| {
                panel.documents.draft = None;
                Ok(())
            }));
        } else {
            out.push(ui.run("Bring selected clip", |panel| panel.bring(None)));
        }
    }
    if view.permissions.annotate || view.permissions.arrange {
        out.push(field(4, "Annotation, link or tag", get));
    }
    if view.permissions.export {
        out.push(field(5, "New file for approved export", get))
    }
    if !panel.documents.open.is_empty()
        && (view.permissions.point || view.permissions.annotate || view.permissions.arrange)
    {
        out.push(field(7, "Range: start,end · region: x,y,width,height", get));
    }
    if !panel.documents.open.is_empty() {
        out.push(field(9, "Find in disclosed parts", get));
        out.push(field(10, "Parts per page", get));
    }
    for item in &view.items {
        let key = item.key;
        line(
            out,
            format!(
                "{} · {:?} · {} · {} bytes · Point {} · retain {} · export {}",
                item.credit,
                item.terms.mode,
                if !item.available {
                    "Unavailable"
                } else if item.newer {
                    "Newer version available"
                } else {
                    "Reviewed"
                },
                item.bytes,
                view.can_point(key),
                view.can_retain(key),
                view.can_export(key)
            ),
        );
        if item.contributor == view.actor {
            if view.permissions.contribute && item.terms.mode == Mode::Live {
                if !item.available && panel.documents.serving.contains_key(&key) {
                    out.push(ui.run("Resume serving reviewed version", move |panel| {
                        let selected = panel
                            .documents
                            .serving
                            .get(&key)
                            .ok_or("Review the source again")?
                            .clone();
                        panel.part(Action::Resume {
                            key,
                            selection: Box::new(selected),
                        })
                    }));
                }
                out.push(ui.run("Signal newer version", move |panel| {
                    panel.part(Action::Newer(key))
                }));
                out.push(ui.run("Review replacement clip", move |panel| {
                    panel.bring(Some(key))
                }));
            }
            out.push(ui.run("Withdraw contribution", move |panel| {
                panel.part(Action::Withdraw(key))
            }));
            if let Some(audience) = &item.audience {
                for m in &view.participants {
                    if m.person == view.actor {
                        continue;
                    }
                    let grant = Approval {
                        key,
                        person: m.person,
                        allow: !audience.contains(&m.person),
                    };
                    let pending = panel.documents.approved.contains(&grant);
                    out.push(ui.run(
                        format!(
                            "{} {} {}",
                            if pending { "Unmark" } else { "Mark" },
                            if grant.allow {
                                "approval for"
                            } else {
                                "removal of"
                            },
                            person(grant.person)
                        ),
                        move |panel| {
                            if pending {
                                panel.documents.approved.retain(|g| g != &grant)
                            } else {
                                panel.documents.approved.push(grant.clone())
                            }
                            Ok(())
                        },
                    ));
                }
            }
        }
        if !item.available {
            continue;
        }
        let Some(selected) = panel.documents.open.get(&key) else {
            out.push(ui.run("Expand selection", move |panel| {
                panel.send(Command::Expand(graph, key));
                Ok(())
            }));
            continue;
        };
        paging::controls(out, &ui, panel, key, selected);
        if view.can_retain(key) {
            out.push(ui.run("Retain for offline reading", move |panel| {
                panel.part(Action::Authorize { key, export: false })
            }))
        }
        if view.can_export(key) {
            out.push(ui.run("Export approved copy", move |panel| {
                panel.part(Action::Authorize { key, export: true })
            }))
        }
        for p in panel.documents.visible(key, selected) {
            show_part(out, selected, p);
            let anchor = Anchor {
                key,
                target: Target::part(&selected.reading.edition, &p.id),
            };
            subject(out, &ui, panel, view, anchor);
            for edge in selected
                .reading
                .edges
                .iter()
                .filter(|e| e.kind == "includes" && e.to == p.id)
            {
                line(out, format!("This use · {}", edge.id));
                let mut target = Target::part(&selected.reading.edition, &p.id);
                target.inclusion.push(edge.id.clone());
                subject(out, &ui, panel, view, Anchor { key, target });
            }
        }
    }
    if !panel.documents.approved.is_empty() {
        out.push(ui.run(
            format!(
                "Confirm {} audience changes",
                panel.documents.approved.len()
            ),
            |panel| {
                let grants = std::mem::take(&mut panel.documents.approved);
                panel.part(Action::Approve(grants))
            },
        ));
    }
    for a in &view.associations {
        line(
            out,
            format!(
                "{} · {:?} · {}",
                person(a.actor),
                a.kind,
                a.anchors
                    .iter()
                    .map(|a| targets::describe(&a.target))
                    .collect::<Vec<_>>()
                    .join(" → ")
            ),
        );
        let id = a.id;
        for endpoint in &a.anchors {
            let target = endpoint.clone();
            let key = target.key;
            out.push(ui.run(format!("Reveal {}", targets::describe(&target.target)), move |panel| {
                panel.documents.reveal = Some(target.clone());
                panel.send(Command::Expand(graph, key));
                Ok(())
            }));
            if view.item(key).is_ok_and(|i| i.contributor == view.actor && i.available)
                && panel.documents.open.contains_key(&key)
            {
                let original = endpoint.clone();
                out.push(ui.run(
                    format!("My source · {}", targets::describe(&original.target)),
                    move |panel| panel.show_original(id, &original),
                ));
            }
        }
        if panel.guest && matches!(a.kind, Relation::Arrangement(_)) {
            if panel.documents.placed(id) {
                out.push(ui.run("Return to local layout", move |panel| {
                    panel.documents.unplace(id);
                    Ok(())
                }));
            } else {
                let entry = a.clone();
                out.push(ui.run("Use this position in my Map", move |panel| {
                    panel.documents.place(&entry)
                }));
            }
        }
        if a.actor == view.actor {
            out.push(ui.run("Undo my change", move |panel| panel.part(Action::Undo(id))))
        }
    }
    for p in &view.points {
        let who = p.actor;
        if p.expires <= coop::now_ms() {
            continue;
        }
        let key = p.anchor.key;
        line(
            out,
            format!(
                "{} points to {} in {}",
                person(who),
                targets::describe(&p.anchor.target),
                key.item
            ),
        );
        let pointed = p.anchor.clone();
        out.push(ui.run("Reveal", move |panel| {
            panel.documents.reveal = Some(pointed.clone());
            panel.send(Command::Expand(graph, key));
            Ok(())
        }));
        if who != view.actor {
            out.push(ui.run("Follow deliberate points", move |panel| {
                panel.documents.attention.following = Some(who);
                panel.send(Command::Expand(graph, key));
                Ok(())
            }));
        } else {
            out.push(ui.run("Stop pointing", |panel| panel.part(Action::StopPointing)))
        }
    }
    if panel.documents.attention.following.is_some() {
        out.push(ui.run("Stop following", |panel| {
            panel.documents.attention.following = None;
            Ok(())
        }));
    }
}

mod offline;
