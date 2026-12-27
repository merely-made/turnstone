use super::*;

pub(in super::super) fn held_bytes(shared: &Shared, member: Uuid) -> Result<Vec<u8>, String> {
    picked::with_source(shared, member, |source| Ok(source.bytes.clone()))
}

pub(in super::super) fn visible_capture(
    page: &TreePage,
    member: Uuid,
    address: &str,
) -> Result<Option<(u64, u64, u64, Option<[f64; 2]>)>, String> {
    let reading = page.shared.reading.borrow();
    let mut active = reading.bindings.iter().filter_map(|(&id, binding)| {
        let slot = binding.slot.borrow();
        if !slot.is_visible()
            || slot.source().address != address
            || forme::document(page, id) != member
        {
            return None;
        }
        let session = slot.session_identity()?;
        let origin = slot
            .part_session()
            .and_then(turnstone::document_parts::media::viewport_origin);
        Some((binding.key, session.instance_id, session.generation, origin))
    });
    let first = active.next();
    if active.next().is_some() {
        return Err("Show only the appearance to capture in Read".into());
    }
    Ok(first)
}

pub(in super::super) fn require_private_source(
    shared: &Shared,
    member: Uuid,
) -> Result<(), String> {
    let reading = shared.reading.borrow();
    if reading
        .deposits
        .keys()
        .any(|id| reading.part_document(*id) == member)
        || reading.clip_sets.restricted(member)
    {
        return Err("This is a retained guest copy. Request Export in Document Co-op.".into());
    }
    Ok(())
}

pub(in super::super) fn held_parts(
    shared: &Shared,
    member: Uuid,
) -> Result<turnstone::document_parts::Reading, String> {
    if !shared.remote_is_shown()
        && let Some(owner) = shared.reading.borrow().current_owner.as_ref()
        && let Some(note) = turnstone::document_parts::citation::Note::get(
            shared.canvas.borrow().graph(),
            member,
            owner,
        )
    {
        return note.reading();
    }
    if !shared.remote_is_shown()
        && let Some(doc) = shared.reading.borrow().clip_sets.held(shared, member)
    {
        return Ok(doc);
    }
    picked::with_source(shared, member, |source| {
        if let Some(doc) = shared.reading.borrow().deposits.get(&member) {
            return Ok(doc.clone());
        }
        let mut doc = turnstone::document_parts::Source {
            owner: "turnstone",
            address: &source.address,
            media_type: &source.media_type,
            bytes: &source.bytes,
            body: std::str::from_utf8(&source.bytes).unwrap_or_default(),
        }
        .read()?;
        for p in doc.parts.iter_mut().filter(|p| p.actions.contains("video")) {
            if ![
                "VideoDecoder",
                "VideoEncoder",
                "EncodedVideoChunk",
                "VideoFrame",
            ]
            .iter()
            .all(|&name| {
                js_sys::Reflect::get(&js_sys::global(), &name.into()).is_ok_and(|v| v.is_function())
            }) {
                p.label = format!("{} · cut unavailable · WebCodecs missing", p.id);
            }
        }
        Ok(turnstone::document_parts::with_document(doc))
    })
}
