use super::*;
use crate::research::ClipAccess;
use crate::retained_clip::{ClipLimits, devices};
use eidetic::ManifestId;

pub(crate) struct Custody {
    pub(crate) access: ClipAccess,
    pub(crate) epoch: u64,
    pub(crate) policy: ClipLimits,
    pub(crate) limits: StorageLimits,
}

impl Custody {
    fn current(&self, cancelled: &AtomicBool) -> Result<(), String> {
        if cancelled.load(Ordering::SeqCst) || (self.access.epoch)() != Some(self.epoch) {
            return Err("Profile custody changed while a clip moved between devices".into());
        }
        Ok(())
    }

    fn reserved(&self) -> Result<usize, &'static str> {
        devices::packed_limit(self.policy)
            .and_then(|bytes| bytes.checked_mul(2))
            .and_then(|bytes| bytes.checked_add(self.access.root.as_os_str().len()))
            .ok_or("Retained clip queue limit exceeded")
    }
}

impl Worker {
    pub(crate) fn pack(
        &self,
        id: ManifestId,
        custody: Custody,
    ) -> Result<Pending<Result<Vec<u8>, String>>, &'static str> {
        let queue = (&custody.limits.clip_queue).into();
        self.submit(queue, custody.reserved()?, move |owner, cancelled| {
            custody.current(cancelled)?;
            let store = owner
                .store(&custody.access.root, false, &custody.limits)
                .map_err(|error| error.to_string())?;
            let budget = custody.limits.budget();
            let mut store = crate::research_storage::BudgetStore { store, budget };
            let packed = devices::pack(&mut store, &*custody.access.sealer, id, custody.policy)?;
            custody.current(cancelled)?;
            Ok(packed)
        })
    }

    pub(crate) fn unpack(
        &self,
        id: ManifestId,
        packed: Vec<u8>,
        now_ms: u64,
        custody: Custody,
    ) -> Result<Pending<Result<(), String>>, &'static str> {
        let queue = (&custody.limits.clip_queue).into();
        self.submit(queue, custody.reserved()?, move |owner, cancelled| {
            custody.current(cancelled)?;
            let sealer = &*custody.access.sealer;
            let arrived = devices::unpack(&packed, id, custody.policy, now_ms, sealer)?;
            custody.current(cancelled)?;
            let store = owner
                .store(&custody.access.root, true, &custody.limits)
                .map_err(|error| error.to_string())?;
            let budget = custody.limits.budget();
            let mut bounded = crate::research_storage::BudgetStore { store, budget };
            arrived.keep(&mut bounded, custody.policy, sealer)?;
            store
                .sync_all()
                .map_err(|error| format!("Retained clip sync failed: {error}"))?;
            custody.current(cancelled)
        })
    }
}
