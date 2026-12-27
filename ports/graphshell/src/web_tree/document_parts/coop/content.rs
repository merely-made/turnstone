use super::*;

/// Resolving an annotation is a local action in the contributor's private
/// graph. Never return the source address or its availability to the room.
fn source_button(id: Uuid, anchor: Anchor) -> Child {
    Box::new(cambium::button(
        format!("My source · {}", targets::describe(&anchor.target)),
        move |page: &mut TreePage, _| {
            let shared = &page.shared;
            let result = (|| -> Result<(), String> {
                let request = {
                    let remote = shared.remote.borrow();
                    let live = remote.live.as_ref().ok_or("Reconnect to review")?;
                    let room = self::room(&live.session)?;
                    let panel = shared.contributions.borrow();
                    let (_, data) = panel
                        .opened
                        .as_ref()
                        .filter(|(k, _)| *k == anchor.key)
                        .ok_or("Reopen the reviewed selection")?;
                    turnstone::document_parts::associations::ReturnRequest::association(
                        &room.parts,
                        id,
                        &anchor,
                        data,
                    )?
                };
                let target = request.original(shared.canvas.borrow().graph())?;
                sets::reveal_original(page, None, target)
            })();
            shared.contributions.borrow_mut().status = match result {
                Ok(()) => "Opening the original selection on your private Map".into(),
                Err(error) => error,
            };
            shared.dirty.set(true);
        },
    ))
}

pub(super) fn items(panel: &Panel, room: &Room, out: &mut Vec<Child>) {
    let v = &room.parts;
    let now = js_sys::Date::now() as u64;
    if let Some(followed) = panel.following {
        out.push(action("Stop following", move |panel, _| {
            if panel.following == Some(followed) {
                panel.following = None;
            }
            Ok(())
        }));
    }
    for item in &v.items {
        let key = item.key;
        out.push(note(format!(
            "{} · {} · {:?}{}{} · Keep {} / Export {}",
            item.credit,
            short(item.contributor),
            item.terms.mode,
            if item.newer {
                " · Newer version available"
            } else {
                ""
            },
            if item.available { "" } else { " · offline" },
            v.can_retain(key),
            v.can_export(key)
        )));
        if item.available {
            if v.points
                .iter()
                .any(|pt| pt.anchor.key == key && pt.expires > now)
            {
                out.push(note("Someone is pointing here"));
                // Keep the action at the indicator. An expanded selection's
                // images and audience controls can fill several screens.
                for point in v
                    .points
                    .iter()
                    .filter(|p| p.anchor.key == key && p.expires > now)
                {
                    let actor = point.actor;
                    let label = format!(
                        "{} points to {}",
                        short(actor),
                        targets::describe(&point.anchor.target)
                    );
                    if actor == v.actor || panel.following == Some(actor) {
                        out.push(note(label));
                    } else {
                        let expected = point.anchor.clone();
                        out.push(action(format!("Follow · {label}"), move |panel, s| {
                            room_check(s, key)?;
                            let now = js_sys::Date::now() as u64;
                            if !self::room(s)?.parts.points.iter().any(|p| {
                                p.actor == actor && p.anchor == expected && p.expires > now
                            }) {
                                return Err("Point changed or expired".into());
                            }
                            panel.following = Some(actor);
                            Ok(())
                        }));
                    }
                    let a = point.anchor.clone();
                    out.push(action(
                        format!("Reveal {}", targets::describe(&a.target)),
                        move |panel, s| targets::reveal(panel, s, a.clone()),
                    ));
                }
            }
            out.push(action("Read approved selection", move |panel, s| {
                room_check(s, key)?;
                s.read_parts(key)?;
                panel.opened = None;
                panel.revealed = None;
                Ok(())
            }));
        }
        if item.contributor == v.actor {
            if item.terms.mode == Mode::Live && v.permissions.contribute {
                if !item.newer {
                    out.push(action("Mark newer version available", move |_, s| {
                        send(s, Action::Newer(key))
                    }));
                }
                if panel.draft.is_some() {
                    out.push(action("Review replacement", move |panel, s| {
                        if self::room(s)?.parts.item(key)?.terms.mode != Mode::Live {
                            return Err("Review the current live version".into());
                        }
                        let d = panel.draft.as_mut().ok_or("No draft")?;
                        d.replaces = Some(key);
                        d.preview = None;
                        Ok(())
                    }));
                }
            }
            out.push(action("Withdraw", move |_, s| {
                send(s, Action::Withdraw(key))
            }));
            for member in &v.participants {
                let person = member.person;
                if person == v.owner || person == v.actor {
                    continue;
                }
                let Some(audience) = &item.audience else {
                    continue;
                };
                let allow = !audience.contains(&person);
                if allow && !v.permissions.contribute {
                    continue;
                }
                let grant = Approval { key, person, allow };
                let label = if panel.approvals.contains(&grant) {
                    "Cancel change for"
                } else if allow {
                    "Approve"
                } else {
                    "Remove"
                };
                out.push(action(
                    format!("{label} {} · this revision", short(person)),
                    move |p, s| {
                        let view = &self::room(s)?.parts;
                        let item = view.item(key)?;
                        if item.contributor != view.actor
                            || item
                                .audience
                                .as_ref()
                                .is_none_or(|a| a.contains(&person) == allow)
                        {
                            return Err("Audience changed. Check the revision again.".into());
                        }
                        if let Some(i) = p.approvals.iter().position(|g| g == &grant) {
                            p.approvals.remove(i);
                        } else {
                            p.approvals.push(grant.clone());
                        }
                        Ok(())
                    },
                ));
            }
        }
    }

    if let Some((key, selection)) = &panel.opened
        && v.item(*key).is_ok_and(|i| i.available)
    {
        targets::reading(panel, room, *key, selection, out);
    }
    if !panel.approvals.is_empty() {
        let requested = panel.approvals.clone();
        for change in &requested {
            out.push(note(format!(
                "{} {} · revision {}",
                if change.allow { "Approve" } else { "Remove" },
                short(change.person),
                change.key.revision
            )));
        }
        out.push(action(
            format!("Confirm {} audience changes", requested.len()),
            move |panel, s| {
                if panel.approvals != requested {
                    return Err("Review the changed audience first".into());
                }
                send(s, Action::Approve(requested.clone()))?;
                panel.approvals.clear();
                Ok(())
            },
        ));
    }
    targets::picked(panel, out);
    if !panel.picked.is_empty() {
        out.push(action("Clear private selection", |p, _| {
            p.picked.clear();
            Ok(())
        }));
    }
    if let Some(anchor) = panel.picked.last()
        && v.can_point(anchor.key)
    {
        let a = anchor.clone();
        out.push(action("Point", move |_, s| {
            send(
                s,
                Action::Point {
                    anchor: a.clone(),
                    expires: js_sys::Date::now() as u64 + 15_000,
                },
            )
        }));
        out.push(action("Stop pointing", |_, s| {
            send(s, Action::StopPointing)
        }));
    }
    if v.permissions.arrange && !panel.picked.is_empty() {
        out.push(action("Arrange selected in a row", |p, s| {
            let n = p.picked.len().saturating_sub(1).max(1);
            let position = (0..p.picked.len())
                .map(|i| [(i * 100 / n) as i64, 50])
                .collect();
            send(
                s,
                Action::Associate {
                    anchors: p.picked.clone(),
                    kind: Relation::Arrangement(position),
                },
            )
        }));
    }
    for a in &v.associations {
        out.push(note(format!(
            "{} · {:?} · {}",
            short(a.actor),
            a.kind,
            a.anchors
                .iter()
                .map(|a| targets::describe(&a.target))
                .collect::<Vec<_>>()
                .join(" → ")
        )));
        if let Relation::Arrangement(positions) = &a.kind {
            targets::arrangement(panel, a.id, &a.anchors, positions, out);
        } else {
            for endpoint in &a.anchors {
                let anchor = endpoint.clone();
                out.push(action(
                    format!("Reveal {}", targets::describe(&anchor.target)),
                    move |p, s| targets::reveal(p, s, anchor.clone()),
                ));
                if v.item(endpoint.key)
                    .is_ok_and(|item| item.contributor == v.actor && item.available)
                    && panel
                        .opened
                        .as_ref()
                        .is_some_and(|(key, _)| *key == endpoint.key)
                {
                    out.push(source_button(a.id, endpoint.clone()));
                }
            }
        }
        if a.actor == v.actor {
            let id = a.id;
            out.push(action("Undo mine", move |_, s| send(s, Action::Undo(id))));
        }
    }
    if v.permissions.annotate && !panel.picked.is_empty() {
        if panel.picked.len() == 2 {
            out.push(action("Link selections", |p, s| {
                send(
                    s,
                    Action::Associate {
                        anchors: p.picked.clone(),
                        kind: Relation::Link("related".into()),
                    },
                )
            }));
        }
        for name in ["Annotate", "Tag", "Group"] {
            if panel.picked.len() != 1 && name != "Group" {
                continue;
            }
            out.push(action(name, move |p, s| {
                let Some(text) = crate::window()?
                    .prompt_with_message(name)
                    .map_err(|_| "Input unavailable")?
                    .filter(|s| !s.trim().is_empty())
                else {
                    return Ok(());
                };
                let kind = match name {
                    "Tag" => Relation::Tag(text),
                    "Group" => Relation::Group(text),
                    _ => Relation::Annotation(text),
                };
                send(
                    s,
                    Action::Associate {
                        anchors: p.picked.clone(),
                        kind,
                    },
                )
            }))
        }
    }
}
