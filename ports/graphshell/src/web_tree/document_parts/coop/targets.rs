//! Local focus and selection never invoke Point. The only remote operation
//! here is an explicit reading request for a newly revealed contribution.
use super::*;
pub(super) use turnstone::document_parts::guest_target::describe;
use turnstone::document_parts::guest_target::{matching, ranged};

pub(super) fn reveal(
    panel: &mut Panel,
    session: &mut RemoteSession,
    anchor: Anchor,
) -> Result<(), String> {
    room_check(session, anchor.key)?;
    if let Some((k, body)) = &panel.opened
        && *k == anchor.key
    {
        if !body.resolves(&anchor.target) {
            return Err("Selection changed".into());
        }
        panel.copies.offset = page_for(body, &anchor);
        panel.matches = None;
        panel.query.clear();
    } else {
        session.read_parts(anchor.key)?;
    }
    panel.revealed = Some(anchor);
    Ok(())
}

pub(super) fn page_for(body: &Selection, anchor: &Anchor) -> usize {
    let i = body
        .reading
        .parts
        .iter()
        .position(|p| p.id == anchor.target.part)
        .unwrap_or(0);
    i / copies::WINDOW * copies::WINDOW
}

fn local(panel: &Panel, key: ItemKey) -> Result<&Selection, String> {
    panel
        .opened
        .as_ref()
        .filter(|(k, _)| *k == key)
        .map(|(_, s)| s)
        .ok_or_else(|| "Reopen this selection first".into())
}

fn pick(out: &mut Vec<Child>, panel: &Panel, label: String, anchor: Anchor) {
    let chosen = panel.picked.contains(&anchor);
    let title = if chosen {
        format!("✓ {label}")
    } else {
        label
    };
    out.push(action(title, move |p, s| {
        room_check(s, anchor.key)?;
        if !local(p, anchor.key)?.resolves(&anchor.target) {
            return Err("Selection changed".into());
        }
        if let Some(i) = p.picked.iter().position(|a| a == &anchor) {
            p.picked.remove(i);
        } else {
            p.picked.push(anchor.clone());
        }
        Ok(())
    }));
}

pub(super) fn picked(panel: &Panel, out: &mut Vec<Child>) {
    for a in &panel.picked {
        out.push(note(format!(
            "Selected privately · {}",
            describe(&a.target)
        )));
    }
    let Some(a) = panel.picked.last() else {
        return;
    };
    if local(panel, a.key).is_err() {
        return;
    }
    let anchor = a.clone();
    out.push(action("Select range, region or interval",move|p,s|{
        room_check(s,anchor.key)?;
        if p.picked.last()!=Some(&anchor){return Err("Selection changed".into());}
        let Some(input)=crate::window()?.prompt_with_message("start,end in Unicode characters from 0 or track units; x,y,width,height in image pixels").map_err(|_|"Input unavailable")? else{return Ok(());};
        let target=ranged(&local(p,anchor.key)?.reading,anchor.target.clone(),&input)?;
        p.picked.pop();
        let narrowed=Anchor{key:anchor.key,target};
        if !p.picked.contains(&narrowed){p.picked.push(narrowed);}
        Ok(())
    }));
}

pub(super) fn reading(
    panel: &Panel,
    room: &Room,
    key: ItemKey,
    selected: &Selection,
    out: &mut Vec<Child>,
) {
    let count = panel
        .matches
        .as_ref()
        .map_or(selected.reading.parts.len(), Vec::len);
    let offset = copies::buttons(panel, room, key, count, out);
    let end = (offset + copies::WINDOW).min(count);
    let first = if end == 0 { 0 } else { offset + 1 };
    out.push(note(format!(
        "{} · {first}–{end} of {count} · {}",
        selected.credit, panel.query
    )));
    out.push(action("Search this reading", move |p, s| {
        room_check(s, key)?;
        let Some(query) = crate::window()?
            .prompt_with_message("Role, label, kind or text · leave blank for all")
            .map_err(|_| "Input unavailable")?
        else {
            return Ok(());
        };
        p.matches = matching(&local(p, key)?.reading, &query);
        p.query = query;
        p.copies.offset = 0;
        p.revealed = None;
        Ok(())
    }));
    out.push(action("Collapse selection", move |p, _| {
        local(p, key)?;
        p.opened = None;
        p.media = None;
        p.revealed = None;
        p.matches = None;
        p.query.clear();
        Ok(())
    }));
    let now = js_sys::Date::now() as u64;
    let r = &selected.reading;
    for slot in offset..end {
        let i = panel.matches.as_ref().map_or(slot, |hits| hits[slot]);
        let Some(part) = r.parts.get(i) else {
            continue;
        };
        let anchor = Anchor {
            key,
            target: Target::part(&r.edition, &part.id),
        };
        let here = |a: &Anchor| a.key == key && a.target.part == part.id;
        let mut label = part.text.as_deref().unwrap_or(&part.label).to_string();
        if room
            .parts
            .points
            .iter()
            .any(|pt| pt.expires > now && here(&pt.anchor))
            || panel.revealed.as_ref().is_some_and(here)
        {
            label = format!("➜ {label}");
        }
        out.push(note(format!(
            "{} · {} · {}",
            part.id, part.label, part.kind
        )));
        for role in &part.roles {
            out.push(note(format!(
                "{} · {} · {}",
                if role.inferred {
                    "Inferred role"
                } else {
                    "Role"
                },
                role.name,
                role.evidence
            )));
        }
        for selector in &part.selectors {
            out.push(note(format!("Target: {selector:?}")));
        }
        pick(out, panel, label, anchor.clone());
        assets::buttons(out, part, Some(key));
        for edge in &r.edges {
            if edge.to == part.id && edge.kind == "includes" {
                let mut usage = anchor.clone();
                usage.target.inclusion.push(edge.id.clone());
                pick(
                    out,
                    panel,
                    format!("This use · {} in {}", edge.id, edge.from),
                    usage,
                );
            }
            if edge.from == part.id {
                let endpoint = Anchor {
                    key,
                    target: Target::part(&r.edition, &edge.to),
                };
                out.push(action(
                    format!("{} → {}", edge.kind, edge.to),
                    move |p, s| reveal(p, s, endpoint.clone()),
                ));
            }
        }
    }
}

pub(super) fn arrangement(
    panel: &Panel,
    id: Uuid,
    anchors: &[Anchor],
    positions: &[[i64; 2]],
    out: &mut Vec<Child>,
) {
    if positions.len() != anchors.len()
        || !positions.iter().flatten().all(|n| (0..=100).contains(n))
    {
        out.push(note(
            "This arrangement uses an unsupported coordinate system.",
        ));
        return;
    }
    if panel.arrangement != Some(id) {
        out.push(action("Apply arrangement locally", move |p, s| {
            if !room(s)?.parts.associations.iter().any(|a| a.id == id) {
                return Err("Arrangement no longer available".into());
            }
            p.arrangement = Some(id);
            Ok(())
        }));
        return;
    }
    out.push(action("Return to local layout", |p, _| {
        p.arrangement = None;
        Ok(())
    }));
    let mut nodes: Vec<Child> = Vec::new();
    for (i, (anchor, [x, y])) in anchors.iter().zip(positions).enumerate() {
        let target = anchor.clone();
        let button = action((i + 1).to_string(), move |p, s| {
            reveal(p, s, target.clone())
        });
        nodes.push(Box::new(el("div", vec![button]).attr(
            "style",
            format!("position:absolute;left:{x}%;top:{y}%;transform:translate(-50%,-50%)"),
        )));
        out.push(note(format!(
            "{} · {} · {x}%, {y}%",
            i + 1,
            describe(&anchor.target)
        )));
    }
    out.push(Box::new(
        el("div", nodes)
            .attr("style", "position:relative;height:180px;margin:22px;")
            .attr("aria-label", "Applied arrangement"),
    ));
}
