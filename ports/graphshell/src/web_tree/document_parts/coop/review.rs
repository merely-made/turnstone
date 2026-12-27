use super::*;
pub(super) fn controls(panel: &Panel, room: &Room, out: &mut Vec<Child>) {
    let Some(d) = &panel.draft else { return };
    let view = &room.parts;
    out.push(note(format!(
        "Credit: {} · {:?} · {} selected",
        d.approved.credit,
        d.terms.mode,
        d.approved.reading.parts.len()
    )));
    let reading = &d.approved.reading;
    out.push(note(format!(
        "Edition {} · {} · {}",
        reading.edition.resource, reading.edition.revision, reading.edition.profile
    )));
    for p in &reading.parts {
        out.push(note(format!("{} · {} · {}", p.id, p.kind, p.label)));
        if let Some(text) = &p.text {
            out.push(note(text.clone()));
        }
        for role in &p.roles {
            out.push(note(format!("Role: {} · {}", role.name, role.evidence)));
        }
        for selector in &p.selectors {
            out.push(note(format!("Target: {selector:?}")));
        }
        for asset in &p.assets {
            if let Some(bytes) = d.approved.assets.get(asset) {
                out.push(note(format!(
                    "Approved resource: {asset} · {} bytes",
                    bytes.len()
                )));
            }
        }
        assets::buttons(out, p, None);
    }
    for edge in &reading.edges {
        out.push(note(format!("{}: {} → {}", edge.kind, edge.from, edge.to)));
    }
    if let Some(replaced) = d.replaces {
        out.push(note(format!(
            "Replace Live revision {}. Existing quotations stay fixed.",
            replaced.revision
        )));
        out.push(action("Keep as separate contribution", |panel, _| {
            let draft = panel.draft.as_mut().ok_or("No preview")?;
            draft.replaces = None;
            draft.preview = None;
            Ok(())
        }));
    }
    if d.terms.mode == Mode::Deposit {
        out.push(note(if temporary::temporary(){
            "Deposit stays with the owner. Losing this guest ends live delivery and freezes earlier audiences. Attribution stays. Exports cannot be recalled."
        }else{"Deposit stays with the owner. Already exported copies cannot be recalled."}));
    } else {
        out.push(note("Live: serve only this revision while connected."))
    }
    out.push(note(format!(
        "Host {} and contributor {} included",
        short(view.owner),
        short(view.actor)
    )));
    for member in &view.participants {
        let p = member.person;
        if p == view.actor || p == view.owner {
            continue;
        }
        let label = if d.audience.contains(&p) {
            "Remove"
        } else {
            "Include"
        };
        out.push(action(format!("{label} {}", short(p)), move |panel, _| {
            let d = panel.draft.as_mut().ok_or("No preview")?;
            d.preview = None;
            if !d.audience.remove(&p) {
                d.audience.insert(p);
            }
            Ok(())
        }));
    }
    for (name, enabled) in [
        ("Deposit", d.terms.mode == Mode::Deposit),
        ("Point", d.terms.point),
        ("Keep", d.terms.retain),
        ("Export", d.terms.export),
    ] {
        out.push(action(
            format!("{}: {}", name, if enabled { "on" } else { "off" }),
            move |panel, _| {
                let d = panel.draft.as_mut().ok_or("No preview")?;
                d.preview = None;
                match name {
                    "Deposit" => d.terms.mode = if enabled { Mode::Live } else { Mode::Deposit },
                    "Point" => d.terms.point = !enabled,
                    "Keep" => d.terms.retain = !enabled,
                    _ => d.terms.export = !enabled,
                }
                Ok(())
            },
        ));
    }
    if d.preview.is_some() {
        out.push(action("Confirm contribution", |panel, session| {
            let d = panel.draft.as_mut().ok_or("No preview")?;
            let c = d
                .preview
                .take()
                .ok_or("Review again")?
                .confirm(self::room(session)?)?;
            session.send_parts(c)?;
            panel.draft = None;
            Ok(())
        }));
    } else {
        out.push(action("Review audience and terms", |panel, session| {
            let d = panel.draft.as_mut().ok_or("No draft")?;
            if !d.saved.get() {
                return Err("Check private storage before contributing".into());
            }
            let room = self::room(session)?;
            let mut audience = d.audience.clone();
            audience.extend([room.parts.actor, room.parts.owner]);
            d.preview = Some(room.preview(d.approved.clone(), d.terms, audience, d.replaces)?);
            Ok(())
        }));
    }
}
