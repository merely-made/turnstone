//! The guest retains the approved reading, not the contributor's private
//! record. A source-side export requires a separate, current permission.
use super::*;
pub use crate::document_parts::retention::reopen_deposit;
use graphshell_host::coop::parts::Selection;

fn material(selection: Selection) -> Result<Material, String> {
    let (clip, parts, context) =
        crate::document_parts::retention::material(selection, crate::denizen::now_ms())?;
    Ok(Material {
        clip,
        parts,
        members: vec![],
        context,
    })
}

impl Worker {
    pub(crate) fn retain_deposit(
        &self,
        access: crate::research::ClipAccess,
        epoch: u64,
        origin: GuestClip,
        selection: Selection,
        limits: StorageLimits,
    ) -> Result<Pending<Result<ManifestId, String>>, String> {
        let policy = super::super::limits()?;
        let reserve = reservation(policy, &access)?
            .checked_add(journal::bound(&limits))
            .ok_or("Guest clip index reservation overflow")?;
        let total = selection
            .assets
            .values()
            .map(Vec::len)
            .chain(
                selection
                    .reading
                    .parts
                    .iter()
                    .filter_map(|p| p.text.as_ref().map(String::len)),
            )
            .try_fold(0usize, usize::checked_add)
            .ok_or("Deposit overflow")?;
        if total as u64 > policy.max_bytes || selection.reading.parts.len() > policy.max_parts {
            return Err("Deposit exceeds the clip budget".into());
        }
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Guest clip custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let held = material(selection)?;
                let native = NativeClip::Document {
                    clip: &held.clip,
                    parts: &held.parts,
                };
                let sealer = &*access.sealer;
                let (id, record) =
                    super::super::stage_native(&native, &held.context, policy, sealer)?;
                check()?;
                let store = owner
                    .store(&access.root, true, &limits)
                    .map_err(|e| e.to_string())?;
                check()?;
                let mut index = journal::load(store, sealer, &limits)?;
                index.record_deposit(origin, id);
                let encoded = journal::encode(&index, sealer, &limits)?;
                check()?;
                let id = super::super::retain_staged(
                    store,
                    &native,
                    &held.context,
                    policy,
                    sealer,
                    &limits,
                    id,
                    record,
                )?;
                // A failed body write never exposes an index entry. Report
                // success only after the sealed index and body are durable.
                journal::save(store, encoded)?;
                check()?;
                Ok(id)
            },
        )
        .map_err(str::to_string)
    }

    pub(crate) fn read_part_members(
        &self,
        access: crate::research::ClipAccess,
        epoch: u64,
        id: ManifestId,
        limits: StorageLimits,
    ) -> Result<Pending<Result<crate::document_parts::retention::RetainedReading, String>>, String>
    {
        let policy = super::super::limits()?;
        let reserve = reservation(policy, &access)?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Clip custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let store = owner
                    .store(&access.root, false, &limits)
                    .map_err(|e| e.to_string())?;
                let mut bounded = crate::research_storage::BudgetStore {
                    store,
                    budget: limits.budget(),
                };
                super::super::read_private_record(&mut bounded, &*access.sealer, id, policy)
                    .map_err(|e| e.to_string())?;
                let local = pollster::block_on(gather::portable_clip::read_local_clip(
                    &mut bounded,
                    Some(&*access.sealer),
                    id,
                    policy,
                ))
                .map_err(|e| e.to_string())?;
                if gather::portable_clip::requires_export_grant(&local.clip) {
                    return Err("Open this contribution through its invited collection".into());
                }
                let result = crate::document_parts::retention::retained_reading(
                    &local,
                    &super::super::address(id),
                )?;
                check()?;
                Ok(result)
            },
        )
        .map_err(str::to_string)
    }

    pub(crate) fn read_deposit(
        &self,
        access: crate::research::ClipAccess,
        epoch: u64,
        origin: GuestClip,
        id: ManifestId,
        limits: StorageLimits,
    ) -> Result<Pending<Result<Selection, String>>, String> {
        let policy = super::super::limits()?;
        let reserve = reservation(policy, &access)?
            .checked_add(journal::bound(&limits))
            .ok_or("Guest clip index reservation overflow")?;
        self.submit(
            (&limits.clip_queue).into(),
            reserve,
            move |owner, cancelled| {
                let check = || {
                    if cancelled.load(Ordering::SeqCst) || (access.epoch)() != Some(epoch) {
                        Err("Guest clip custody changed".to_owned())
                    } else {
                        Ok(())
                    }
                };
                check()?;
                let store = owner
                    .store(&access.root, false, &limits)
                    .map_err(|e| e.to_string())?;
                let index = journal::load(store, &*access.sealer, &limits)?;
                if !index.matches_deposit(origin, id) {
                    return Err("Offline copy belongs to another recipient or contribution".into());
                }
                check()?;
                let mut bounded = crate::research_storage::BudgetStore {
                    store,
                    budget: limits.budget(),
                };
                super::super::require_existing_seals(&mut bounded, [id])
                    .map_err(|e| e.to_string())?;
                let local = pollster::block_on(gather::portable_clip::read_local_clip(
                    &mut bounded,
                    Some(&*access.sealer),
                    id,
                    policy,
                ))
                .map_err(|e| e.to_string())?;
                super::super::require_existing_seals(
                    &mut bounded,
                    local.payloads.iter().map(|p| p.id),
                )
                .map_err(|e| e.to_string())?;
                let selection = reopen_deposit(&local)?;
                check()?;
                Ok(selection)
            },
        )
        .map_err(str::to_string)
    }
}

fn reservation(policy: ClipLimits, access: &crate::research::ClipAccess) -> Result<usize, String> {
    usize::try_from(policy.max_bytes)
        .ok()
        .and_then(|n| n.checked_add(policy.max_record_bytes))
        .and_then(|n| n.checked_mul(2))
        .and_then(|n| n.checked_add(access.root.as_os_str().len()))
        .ok_or_else(|| "Deposit queue overflow".into())
}
