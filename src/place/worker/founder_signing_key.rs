// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Gemot authors delegation facts under the scope-derived key that signed
/// the certificate, not the master key. The key signs where the provider
/// keeps it (dramatis persona document D92).
pub fn founder_signing_key<'a>(
    identity: &'a dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<stickleback::DerivedKey<'a, dyn IdentityProvider + 'a>, String> {
    stickleback::DerivedKey::new(identity, &delegation_signing_salt(&place_scope(moot)))
        .map_err(|error| format!("read place delegation signing key: {error}"))
}

/// The place's founding key, signing where the provider keeps it.
pub fn founding_key<'a>(
    identity: &'a dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<stickleback::DerivedKey<'a, dyn IdentityProvider + 'a>, String> {
    stickleback::DerivedKey::new(identity, &founding_salt(moot))
        .map_err(|error| format!("read place founding key: {error}"))
}

/// A provider as the shared handle a place's derived writers keep (dramatis
/// persona document D92).
pub fn shared<T: crate::place::lanes::PlaceIdentity + 'static>(
    identity: &Arc<T>,
) -> Arc<dyn crate::place::lanes::PlaceIdentity> {
    Arc::clone(identity) as Arc<dyn crate::place::lanes::PlaceIdentity>
}

/// The place identity as the provider Gemot's writers keep.
pub(super) fn provider(
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
) -> Arc<dyn IdentityProvider> {
    Arc::clone(identity) as Arc<dyn IdentityProvider>
}
