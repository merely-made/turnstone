use super::SharedCopies;
use crate::retained_clip::{ClipRequest, request};
use browsing::beside::clips;
use browsing::records::{Kept, Part};
use domain_store::{RecordMere, SessionDomain};
use eidetic::{Hash, ManifestId};
use kernel::graph::Graph;
use pandect::SessionId;
use std::collections::HashSet;

pub(crate) trait Domain: SessionDomain + RecordMere {}

impl<D: SessionDomain + RecordMere> Domain for D {}

pub(crate) fn shown_clips(graph: &Graph) -> HashSet<ManifestId> {
    let pages = graph.nodes().map(|(_, page)| page.url());
    pages
        .filter_map(|url| match request(url) {
            Ok(Some(ClipRequest::Read(id))) => Some(id),
            _ => None,
        })
        .collect()
}

pub(crate) fn store_clip(
    domain: &dyn Domain,
    packed: Vec<u8>,
    now_ms: u64,
) -> Result<Kept, String> {
    let hash = Hash::of(&packed).to_hex();
    let reference = domain.store(packed)?;
    Ok(Kept {
        changed_at_ms: now_ms,
        parts: vec![Part { hash, reference }],
    })
}

pub(crate) fn fetch_clip(
    domain: &dyn Domain,
    copies: &SharedCopies,
    local: SessionId,
    id: ManifestId,
) -> Result<Vec<u8>, String> {
    let copy = copies.load(local)?.and_then(|copy| copy.held);
    let (_, graph) = copy.ok_or("this session is not shared")?;
    let kept = clips(&graph)?.remove(&id.0.to_hex());
    let parts = kept.ok_or("the device that kept this clip has not shared it yet")?;
    let [part] = <[Part; 1]>::try_from(parts.parts)
        .map_err(|_| "this clip was shared by a newer Turnstone")?;
    let packed = domain
        .body(part.reference)
        .map_err(|reason| format!("the device that kept this clip cannot be reached: {reason}"))?;
    if Hash::of(&packed).to_hex() != part.hash {
        return Err("the clip that arrived is not the one that was shared".into());
    }
    Ok(packed)
}
