// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Each plain receipt is refused by name; none is recovered from.
pub(super) fn emit_capture_recovery(
    state: &mut Option<(FjallStore, BrowsingMemory)>,
    custody: &SourceCustody,
    capture_generation: uuid::Uuid,
    out: &Emitter<Update>,
    limits: &crate::research_storage::StorageLimits,
) {
    let Some(custody_epoch) = custody.snapshot() else {
        return;
    };
    let Some((store, _)) = state.as_mut() else {
        return;
    };
    let mut bounded = crate::research_storage::BudgetStore {
        store,
        budget: limits.budget(),
    };
    let updates: Vec<_> = match source_capture_receipts::keys(&mut bounded) {
        Ok(keys) => keys
            .iter()
            .map(|key| Update::SourceCaptureRecoveryFailed {
                capture_generation,
                error: source_capture_receipts::refusal(key).into(),
            })
            .collect(),
        Err(error) => vec![Update::SourceCaptureRecoveryFailed {
            capture_generation,
            error: error.into(),
        }],
    };
    for update in updates {
        if !custody.remains_current(Some(custody_epoch)) {
            break;
        }
        out.emit(update);
    }
}

pub(super) fn all(
    state: &mut Option<(FjallStore, BrowsingMemory)>,
    sealed: Option<&mut FjallStore>,
    custody: &SourceCustody,
    directory: &Path,
    generation: uuid::Uuid,
    out: &Emitter<Update>,
    limits: &crate::research_storage::StorageLimits,
) {
    emit_capture_recovery(state, custody, generation, out, limits);
    if let Some(store) = sealed {
        emit_sealed_capture_recovery(store, custody, directory, generation, out, limits);
    }
}
