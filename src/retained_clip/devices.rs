use super::*;
use eidetic::clip_profile::{ClipPartV1, RetainedClipV1};
use gather::portable_clip::{PartInput, retain_clip};

const VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Heading {
    version: u32,
    clip: RetainedClipV1,
    sizes: Vec<u64>,
}

pub(super) struct Arrived {
    id: ManifestId,
    clip: eidetic::clip_profile::PortableClipV1,
    selected: Vec<PartInput>,
    backing: Vec<PartInput>,
    context: CaptureContext,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub(super) fn packed_limit(policy: ClipLimits) -> Option<usize> {
    let record = policy.max_record_bytes.checked_mul(2)?;
    usize::try_from(policy.max_bytes).ok()?.checked_add(record)
}

pub(super) fn pack(
    store: &mut dyn eidetic::Store,
    sealer: &dyn eidetic::PayloadSealer,
    id: ManifestId,
    policy: ClipLimits,
) -> Result<Vec<u8>, String> {
    read_store(store, Some(sealer), id, policy).map_err(text)?;
    let clip: RetainedClipV1 = pollster::block_on(eidetic::load_typed_sealed(
        store,
        &mut eidetic::NoFetcher,
        Some(sealer),
        id,
    ))
    .map_err(text)?
    .ok_or("Retained clip missing")?;
    let (mut sizes, mut bodies, mut total) = (Vec::new(), Vec::new(), 0u64);
    for part in clip.clip.parts.iter().chain(&clip.private_backing) {
        let manifest = pollster::block_on(eidetic::manifest::load_manifest(store, part.manifest))
            .map_err(text)?
            .ok_or("A part of this clip is missing")?;
        total = total
            .checked_add(manifest.byte_size)
            .filter(|total| *total <= policy.max_bytes)
            .ok_or("This clip is larger than the configured limit")?;
        let body = pollster::block_on(eidetic::resolve_sealed_blob(
            store,
            &mut eidetic::NoFetcher,
            Some(sealer),
            &manifest,
        ))
        .map_err(text)?;
        sizes.push(body.len() as u64);
        bodies.push(body);
    }
    let heading = Heading {
        version: VERSION,
        clip,
        sizes,
    };
    let packed = crate::packed::join(&heading, &bodies)?;
    if packed_limit(policy).is_none_or(|limit| packed.len() > limit) {
        return Err("This clip is larger than the configured limit".into());
    }
    Ok(packed)
}

fn inputs(parts: Vec<ClipPartV1>, bodies: &mut std::vec::IntoIter<Vec<u8>>) -> Vec<PartInput> {
    parts
        .into_iter()
        .zip(bodies)
        .map(|(part, bytes)| PartInput {
            name: part.name,
            role: part.role,
            media_type: part.media_type,
            bytes,
            dependencies: part.dependencies,
        })
        .collect()
}

pub(super) fn unpack(
    packed: &[u8],
    id: ManifestId,
    policy: ClipLimits,
    now_ms: u64,
    sealer: &dyn eidetic::PayloadSealer,
) -> Result<Arrived, String> {
    const DAMAGED: &str = "The clip from another device is damaged";
    if packed_limit(policy).is_none_or(|limit| packed.len() > limit) {
        return Err("The clip from another device is larger than the configured limit".into());
    }
    let (heading, bodies) =
        crate::packed::split(packed, |heading: &Heading| &heading.sizes).ok_or(DAMAGED)?;
    if heading.version != VERSION {
        return Err("The clip comes from a newer Turnstone".into());
    }
    let RetainedClipV1 {
        mut clip,
        private_backing,
    } = heading.clip;
    if bodies.len() != clip.parts.len() + private_backing.len() {
        return Err(DAMAGED.into());
    }
    let mut bodies = bodies.into_iter();
    let selected = inputs(std::mem::take(&mut clip.parts), &mut bodies);
    let backing = inputs(private_backing, &mut bodies);
    let context = CaptureContext {
        source: clip.source.clone(),
        capture_id: clip.capture_id.clone(),
        provenance: ProvenanceRecord::self_imported("this person's other device"),
        trust: TrustEnvelope::self_asserted(),
        captured_at: Timestamp(now_ms),
    };
    let arrived = Arrived {
        id,
        clip,
        selected,
        backing,
        context,
    };
    arrived.retain(&mut eidetic::MemoryBackend::new(), policy, sealer)?;
    Ok(arrived)
}

impl Arrived {
    fn retain(
        &self,
        store: &mut dyn eidetic::Store,
        policy: ClipLimits,
        sealer: &dyn eidetic::PayloadSealer,
    ) -> Result<(), String> {
        let retained = pollster::block_on(retain_clip(
            store,
            Some(sealer),
            self.clip.clone(),
            self.selected.clone(),
            self.backing.clone(),
            &self.context,
            policy,
        ))
        .map_err(text)?;
        if retained != self.id {
            return Err("The clip from another device is not the one its page names".into());
        }
        read_store(store, Some(sealer), self.id, policy).map_err(text)?;
        Ok(())
    }

    pub(super) fn keep(
        &self,
        store: &mut dyn eidetic::Store,
        policy: ClipLimits,
        sealer: &dyn eidetic::PayloadSealer,
    ) -> Result<(), String> {
        let parts = self.selected.iter().chain(&self.backing);
        let parts = parts.map(|part| ManifestId::from_hash(Hash::of(&part.bytes)));
        require_existing_seals(store, std::iter::once(self.id).chain(parts)).map_err(text)?;
        self.retain(store, policy, sealer)
    }
}

#[cfg(test)]
#[path = "devices_tests.rs"]
mod tests;
