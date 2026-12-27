//! The file picker saves an address and metadata. While this tab still owns
//! the same member, let Map and Read inspect the supplied bytes in memory.
//! Never put those bytes in a graph facet, a snapshot, or an invited view.
use super::*;
use kernel::graph::SurfaceNodeLifetime;

pub(super) struct Picked {
    owner: (Uuid, String),
    lifetime: SurfaceNodeLifetime,
    source: HeldContent,
}

impl Reading {
    pub(in crate::web_tree) fn hold_pick(
        &mut self,
        owner: (Uuid, String),
        member: Uuid,
        lifetime: SurfaceNodeLifetime,
        source: HeldContent,
    ) {
        self.picked.insert(
            member,
            Picked {
                owner,
                lifetime,
                source,
            },
        );
    }

    pub(super) fn reconcile_picks(&mut self, page: &TreePage, owner: Option<&(Uuid, String)>) {
        if page.product.is_none() {
            self.picked.clear();
            return;
        }
        // A save temporarily takes the product out of the view. Wait for
        // the owning graph to return before testing its membership.
        let Some(owner) = owner else { return };
        let canvas = page.shared.canvas.borrow();
        let graph = canvas.graph();
        self.picked.retain(|member, pick| {
            &pick.owner == owner
                && graph.surface_node_lifetime(*member) == Some(pick.lifetime)
                && graph
                    .get_node_by_id(*member)
                    .is_some_and(|(_, n)| n.url() == pick.source.address)
        });
    }
}

pub(in crate::web_tree) fn appearance(
    shared: &Rc<Shared>,
    access: Uuid,
    document: Uuid,
    address: &str,
) -> Option<Appearance> {
    if shared.remote_is_shown() {
        return None;
    }
    if address.starts_with("turnstone:research-note/") {
        let note = turnstone::document_parts::citation::Note::get(
            shared.canvas.borrow().graph(),
            document,
            shared.reading.borrow().current_owner.as_ref()?,
        )?;
        if note.address() != address {
            return None;
        }
        return Some(super::appearance(shared, access, note_source(&note)));
    }
    let source = {
        let reading = shared.reading.borrow();
        let pick = reading.picked.get(&document)?;
        if pick.source.address != address {
            return None;
        }
        if let Some(binding) = reading.bindings.get(&access)
            && binding.slot.borrow().source().address == address
        {
            return Some(Appearance::Ready {
                key: binding.key,
                slot: binding.slot.clone(),
                status: reading.statuses.get(&access).cloned().unwrap_or_default(),
            });
        }
        pick.source.clone()
    };
    shared.reading.borrow_mut().set_status(
        access,
        "File contents held in this tab · only the reference was saved".into(),
    );
    Some(super::appearance(shared, access, source))
}

pub(super) fn with_source<T>(
    shared: &Shared,
    member: Uuid,
    read: impl FnOnce(&HeldContent) -> Result<T, String>,
) -> Result<T, String> {
    if shared.remote_is_shown() {
        return Err("Return to your private Map to inspect held documents".into());
    }
    let reading = shared.reading.borrow();
    let canvas = shared.canvas.borrow();
    let graph = canvas.graph();
    let (_, node) = graph.get_node_by_id(member).ok_or("Document unavailable")?;
    if let Some(owner) = &reading.current_owner
        && let Some(note) = turnstone::document_parts::citation::Note::get(graph, member, owner)
    {
        return read(&note_source(&note));
    }
    if let Some(pick) = reading.picked.get(&member)
        && graph.surface_node_lifetime(member) == Some(pick.lifetime)
        && node.url() == pick.source.address
        && pick.owner.0.to_string() == reading.scope
        && pick.owner.1 == reading.persona
    {
        return read(&pick.source);
    }
    if let Some(binding) = reading.bindings.get(&reading.part_access(member)?) {
        let slot = binding.slot.borrow();
        let source = slot.source();
        if source.address == node.url() {
            return read(source);
        }
    }
    Err("Reference only · open a held reading or choose this file again".into())
}

fn note_source(note: &turnstone::document_parts::citation::Note) -> HeldContent {
    HeldContent {
        address: note.address(),
        title: note.title.clone(),
        media_type: "text/plain".into(),
        bytes: note.body().into_bytes(),
        engine: None,
        media: None,
    }
}
