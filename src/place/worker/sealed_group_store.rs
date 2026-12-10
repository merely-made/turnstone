// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(super) fn sealed_group_store(
    session_dir: &Path,
    identity: &dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<SealedRecordStorage, String> {
    // A released secret, never a keypair (dramatis persona document D93).
    let key = identity
        .derive_secret(&place_secret_salt(moot))
        .map_err(|error| format!("derive place secret key: {error}"))?;
    Ok(SealedRecordStorage::open_with_key(
        place_secrets_dir(session_dir),
        *key,
    ))
}
