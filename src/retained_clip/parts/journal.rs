//! Serialized by the same owner as the clip store. Only ciphertext and
//! its seal marker occupy the local association slot. The graph receives
//! a clip resource and the association, never this private source index.
use super::*;
use crate::research::ClipAccess;
use crate::research_storage::BudgetStore;
use eidetic::{PayloadSealer, SealedBlobRef};
use muniment::{Backend, FjallStore};
use serde::{Deserialize, Serialize};

const KEY: &str = "turnstone/document-parts/index/v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u8,
    digest: Hash,
    marker: SealedBlobRef,
    sizes: [u64; 1],
}

pub(super) fn bound(limits: &StorageLimits) -> usize {
    limits
        .recovery
        .max_value_bytes
        .min(limits.operation_read.max_value_bytes)
        .min(limits.owner_read.max_value_bytes)
}
pub(super) fn load(
    store: &FjallStore,
    sealer: &dyn PayloadSealer,
    limits: &StorageLimits,
) -> Result<Index, String> {
    let bounded = BudgetStore {
        store,
        budget: limits.budget(),
    };
    let Some(packed) = pollster::block_on(bounded.get(KEY)).map_err(|e| e.to_string())? else {
        return Ok(Index::default());
    };
    if packed.len() > bound(limits) {
        return Err("Clip index exceeds the configured value limit".into());
    }
    let (header, bodies) =
        crate::packed::split::<Header>(&packed, |h| &h.sizes).ok_or("Corrupt clip index")?;
    if header.version != 1 {
        return Err("Unsupported clip index version".into());
    }
    let data = sealer
        .unseal(&header.digest, &header.marker, &bodies[0])
        .map_err(|e| e.to_string())?;
    if data.len() > bound(limits) || Hash::of(&data) != header.digest {
        return Err("Invalid clip index bytes".into());
    }
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}

pub(super) fn encode(
    index: &Index,
    sealer: &dyn PayloadSealer,
    limits: &StorageLimits,
) -> Result<Vec<u8>, String> {
    let clear = serde_json::to_vec(index).map_err(|e| e.to_string())?;
    let digest = Hash::of(&clear);
    let (data, marker) = sealer.seal(&digest, &clear).map_err(|e| e.to_string())?;
    let header = Header {
        version: 1,
        digest,
        marker,
        sizes: [data.len() as u64],
    };
    let packed = crate::packed::join(&header, &[data])?;
    if packed.len() > bound(limits) {
        return Err("Clip index exceeds the configured value limit".into());
    }
    Ok(packed)
}

pub(super) fn save(store: &FjallStore, encoded: Vec<u8>) -> Result<(), String> {
    pollster::block_on(store.put(KEY, &encoded))
        .map_err(|e| format!("Clip index update failed: {e}"))?;
    store
        .sync_all()
        .map_err(|e| format!("Clip index sync failed: {e}"))
}

impl Worker {
    pub(crate) fn read_parts_index(
        &self,
        access: ClipAccess,
        epoch: u64,
        limits: StorageLimits,
    ) -> Result<Pending<Result<Index, String>>, String> {
        let reserve = bound(&limits)
            .checked_add(access.root.as_os_str().len())
            .ok_or("Clip index queue overflow")?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Clip index retired or custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                if !access
                    .root
                    .join(super::super::STORE_DIR)
                    .try_exists()
                    .map_err(|e| e.to_string())?
                {
                    return Ok(Index::default());
                }
                let store = owner
                    .store(&access.root, false, &limits)
                    .map_err(|e| e.to_string())?;
                let index = load(store, &*access.sealer, &limits)?;
                check()?;
                Ok(index)
            },
        )
        .map_err(str::to_string)
    }

    pub(crate) fn parts_attached(
        &self,
        access: ClipAccess,
        epoch: u64,
        id: ManifestId,
        graph: String,
        limits: StorageLimits,
    ) -> Result<Pending<Result<(), String>>, String> {
        self.edit_index(access, epoch, limits, move |index, _, _| {
            index.attached(id, &graph)
        })
    }

    pub(crate) fn group_parts(
        &self,
        access: ClipAccess,
        epoch: u64,
        set: Set,
        limits: StorageLimits,
    ) -> Result<Pending<Result<(), String>>, String> {
        self.edit_index(access, epoch, limits, move |index, _, _| {
            index.group(set.id, set.members).map(|_| ())
        })
    }

    pub(crate) fn ungroup_parts(
        &self,
        access: ClipAccess,
        epoch: u64,
        id: Uuid,
        limits: StorageLimits,
    ) -> Result<Pending<Result<(), String>>, String> {
        self.edit_index(access, epoch, limits, move |index, _, _| {
            index.ungroup(id);
            Ok(())
        })
    }

    pub(crate) fn group_clip_nodes(
        &self,
        access: ClipAccess,
        epoch: u64,
        graph: String,
        ids: Vec<ManifestId>,
        limits: StorageLimits,
    ) -> Result<Pending<Result<Set, String>>, String> {
        let policy = super::super::limits()?;
        if ids.is_empty() || ids.len().saturating_mul(size_of::<ManifestId>()) > bound(&limits) {
            return Err("Empty or oversized clip group".into());
        }
        self.edit_index(access, epoch, limits, move |index, store, sealer| {
            for &id in &ids {
                if index.entry(id, &graph).is_some() {
                    continue;
                }
                let record = super::super::read_private_record(store, sealer, id, policy)
                    .map_err(|e| e.to_string())?;
                if record.clip.parts.len() > policy.max_parts {
                    return Err("Selected clip exceeds member limit".into());
                }
                index.register_clip(&graph, id, &record.clip)?;
            }
            index.group_nodes(&graph, &ids)
        })
    }

    fn edit_index<T: Send + 'static>(
        &self,
        access: ClipAccess,
        epoch: u64,
        limits: StorageLimits,
        change: impl FnOnce(
            &mut Index,
            &mut dyn eidetic::Store,
            &dyn PayloadSealer,
        ) -> Result<T, String>
        + Send
        + 'static,
    ) -> Result<Pending<Result<T, String>>, String> {
        let reserve = bound(&limits)
            .checked_add(access.root.as_os_str().len())
            .ok_or("Clip index queue overflow")?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Clip index retired or custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let store = owner
                    .store(&access.root, false, &limits)
                    .map_err(|e| e.to_string())?;
                let mut index = load(store, &*access.sealer, &limits)?;
                let mut bounded = BudgetStore {
                    store,
                    budget: limits.budget(),
                };
                let value = change(&mut index, &mut bounded, &*access.sealer)?;
                let encoded = encode(&index, &*access.sealer, &limits)?;
                check()?;
                save(store, encoded)?;
                Ok(value)
            },
        )
        .map_err(str::to_string)
    }
}
