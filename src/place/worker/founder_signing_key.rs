use super::*;

#[cfg(test)]
pub fn founder_signing_key<'a>(
    identity: &'a dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<stickleback::DerivedKey<'a, dyn IdentityProvider + 'a>, String> {
    stickleback::DerivedKey::new(identity, &delegation_signing_salt(&place_scope(moot)))
        .map_err(|error| format!("read place delegation signing key: {error}"))
}

pub fn founding_key<'a>(
    identity: &'a dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<stickleback::DerivedKey<'a, dyn IdentityProvider + 'a>, String> {
    stickleback::DerivedKey::new(identity, &founding_salt(moot))
        .map_err(|error| format!("read place founding key: {error}"))
}

pub fn shared<T: crate::place::lanes::PlaceIdentity + 'static>(
    identity: &Arc<T>,
) -> Arc<dyn crate::place::lanes::PlaceIdentity> {
    Arc::clone(identity) as Arc<dyn crate::place::lanes::PlaceIdentity>
}

pub(super) fn provider(
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
) -> Arc<dyn IdentityProvider> {
    Arc::clone(identity) as Arc<dyn IdentityProvider>
}
