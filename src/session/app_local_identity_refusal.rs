// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The refusal for an identity still held in Turnstone's own root, from
/// before identity moved to the family-shared root. Nothing is moved; the
/// shared root alone is read.
pub fn app_local_identity_refusal(data_root: &Path) -> Option<String> {
    [
        sporran::wallet_store::IDENTITY_DIR,
        sporran::PERSONAS_DIR,
    ]
    .into_iter()
    .map(|dir| data_root.join(dir))
    .find(|dir| dir.is_dir())
    .map(|dir| {
        crate::old_form::refusal(
            &dir,
            "an identity in Turnstone's own root, before the family-shared root",
        )
    })
}
