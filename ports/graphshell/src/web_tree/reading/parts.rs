//! Resolve across actual reader slots. Pending actions die with a slot, a
//! graph lifetime or a changed edition; obtaining a target does not open it.
use super::super::document_parts::PANE;
use super::*;
use chirograph::document::{Edition, Reading as Doc};
use turnstone::document_parts::{self as parts, Target};

pub(super) enum Reveal {
    Session(Task),
    Selection,
}

pub(super) struct Task {
    member: Uuid,
    target: Target,
    lifetime: kernel::graph::SurfaceNodeLifetime,
    scope: String,
    persona: String,
    key: u64,
}

impl super::Reading {
    pub(in crate::web_tree) fn selection_waiting(&self) -> bool {
        matches!(self.pending_reveal, Some(Reveal::Selection))
    }

    pub(in crate::web_tree) fn take_selection_view(&mut self) -> bool {
        self.pending_reveal.take_if(|r| matches!(r, Reveal::Selection)).is_some()
    }

    pub(super) fn part_document(&self, access:Uuid)->Uuid{
        self.part_appearances.get(&access).copied().unwrap_or(access)
    }
    pub(super) fn part_access(&self,id:Uuid)->Result<Uuid,String>{
        let matches=|m:Uuid| self.part_document(m)==id && self.bindings.contains_key(&m);
        if let Some(current)=self.current_page.filter(|m|matches(*m)){return Ok(current)}
        let mut all=self.bindings.keys().copied().filter(|m|matches(*m));
        let mut shown=all.clone().filter(|m|self.bindings[m].slot.borrow().is_visible());
        if let Some(one)=shown.next(){
            if shown.next().is_none(){return Ok(one)}
            return Err("Select the intended appearance in Read".into());
        }
        let first=all.next().ok_or("Open this document in Read first")?;
        if all.next().is_some(){return Err("Select the intended appearance in Read".into())}
        Ok(first)
    }
}
fn slot(shared: &Shared, id: Uuid) -> Result<Rc<RefCell<ContentSlot>>, String> {
    picked::with_source(shared, id, |source| {
        let reading = shared.reading.borrow();
        let binding = reading
            .bindings
            .get(&reading.part_access(id)?)
            .ok_or("Open this document in Read first")?;
        {
            let bound = binding.slot.borrow();
            let held = bound.source();
            if held.address != source.address || held.bytes != source.bytes {
                return Err("Read is showing a different edition".into());
            }
        }
        Ok(binding.slot.clone())
    })
}

pub(in crate::web_tree) fn observed_parts(shared: &Shared, member: Uuid) -> Result<Doc, String> {
    // Generated presentations of deposits and clip sets are not additional
    // authority to see the renderer's internal markup.
    require_private_source(shared, member)?;
    if shared
        .reading
        .borrow()
        .clip_sets
        .held(shared, member)
        .is_some()
    {
        return Err("This clip already exposes its approved structure".into());
    }
    let slot = slot(shared, member)?;
    let held = slot.borrow();
    let identity = held.session_identity().ok_or("No retained session")?;
    let mut edition = Edition::new(
        "turnstone",
        &held.source().address,
        format!("{member}:{}", identity.instance_id),
        "genet.observed/1",
    );
    edition.generation = Some(identity.generation);
    parts::observation::live(held.part_session().ok_or("Reader unavailable")?, edition)
        .map(parts::with_document)
}

pub(in crate::web_tree) fn matching_parts(
    shared: &Shared,
    member: Uuid,
    t: &Target,
) -> Result<Doc, String> {
    let doc = if t.edition.representation == "observed"
        && !shared.reading.borrow().deposits.contains_key(&member)
        && shared
            .reading
            .borrow()
            .clip_sets
            .held(shared, member)
            .is_none()
    {
        observed_parts(shared, member)?
    } else {
        held_parts(shared, member)?
    };
    if !doc.contains(t) {
        return Err("Document changed · refresh parts".into());
    }
    Ok(doc)
}

pub(in crate::web_tree) fn from_read(shared: &Shared, member: Uuid) -> Result<(), String> {
    let slot = slot(shared, member)?;
    let mut views = shared.parts.borrow_mut();
    let view = views.get(PANE);
    let map = view.maps.get(&member).ok_or("Expand this document first")?;
    let targets = parts::session_targets(
        map.reading(),
        slot.borrow().part_session().ok_or("No reader")?,
    )?;
    matching_parts(shared, member, &targets[0])?;
    view.reveal_selection(member, &targets)
}

fn show_selection(shared: &Shared, member: Uuid, target: &Target) -> Result<(), String> {
    shared.parts.borrow_mut().get(PANE).show_selection(member, target, || {
        require_private_source(shared, member)?;
        Ok((
            super::super::document_parts::media::held(shared, member, target)?,
            super::clip_limits()?.max_bytes,
        ))
    })
}

/// False means that the held, exact selection already occupies the Map pane.
/// Only a candidate for actual reader focus may enter normal Read navigation.
pub(in crate::web_tree) fn queue_reveal(
    shared: &Shared,
    member: Uuid,
    target: Option<Target>,
) -> Result<bool, String> {
    shared.reading.borrow_mut().pending_reveal = None;
    let Some(target) = target else {
        slot(shared, member)?;
        return Ok(true);
    };
    let doc = matching_parts(shared, member, &target)?;
    if !parts::native_reveal_candidate(&doc, &target)
        || target.edition.profile == "retained-clip/1"
        || parts::selected_text(&doc, &target).is_err()
        || slot(shared, member).is_err()
    {
        show_selection(shared, member, &target)?;
        return Ok(false);
    }
    let lifetime = shared
        .canvas
        .borrow()
        .graph()
        .surface_node_lifetime(member)
        .ok_or("Document removed")?;
    let mut reading = shared.reading.borrow_mut();
    let key = reading.bindings[&reading.part_access(member)?].key;
    reading.pending_reveal = Some(Reveal::Session(Task {
        member,
        target,
        lifetime,
        scope: reading.scope.clone(),
        persona: reading.persona.clone(),
        key,
    }));
    Ok(true)
}

pub(super) fn poll(page: &TreePage) {
    let shared = &page.shared;
    let Some(Reveal::Session(task)) = shared.reading.borrow_mut()
        .pending_reveal.take_if(|r| matches!(r, Reveal::Session(_))) else {
        return;
    };
    let id = task.member;
    if shared.remote_is_shown()
        || shared.canvas.borrow().graph().surface_node_lifetime(id) != Some(task.lifetime)
    {
        return;
    }
    let ready = {
        let reading = shared.reading.borrow();
        if reading.scope != task.scope || reading.persona != task.persona {
            return;
        }
        if reading.current_page.is_some_and(|m| reading.part_document(m) != id)
            && !super::super::location::needs_poll(page)
        {
            return;
        }
        reading.part_access(id).is_ok_and(|access|reading.bindings[&access].slot.borrow().is_visible())
    };
    if !ready {
        if super::super::location::needs_poll(page)
            || shared.reading.borrow().current_page.is_some_and(|m|shared.reading.borrow().part_document(m)==id)
        {
            shared.reading.borrow_mut().pending_reveal = Some(Reveal::Session(task));
        }
        return;
    }
    let result = (|| {
        let doc = matching_parts(shared, id, &task.target)?;
        let text = parts::selected_text(&doc, &task.target).ok();
        let slot = slot(shared, id)?;
        if shared.reading.borrow().bindings.get(&shared.reading.borrow().part_access(id)?).map(|b| b.key) != Some(task.key)
        {
            return Err("Reading appearance changed".to_string());
        }
        let focused = slot.borrow_mut().reveal_part(|session| {
            parts::reveal_in_session(session, &doc, &task.target, text.as_deref())
        });
        if focused.is_err() {
            show_selection(shared, id, &task.target)?;
            shared.reading.borrow_mut().pending_reveal = Some(Reveal::Selection);
            return Ok(None);
        }
        Ok(Some(format!("Shown in Read · {}", task.target.part)))
    })();
    if let Some(message) = result.unwrap_or_else(Some) {
        shared.parts.borrow_mut().get(PANE).status = message.clone();
        shared.reading.borrow_mut().statuses.insert(id, message);
    }
    shared.dirty.set(true);
}
