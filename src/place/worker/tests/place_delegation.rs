use super::*;

pub(crate) fn place_delegation(
    founder: &InMemoryProvider,
    moot: [u8; 32],
    subject: [u8; 32],
) -> SignedDelegationCertificate {
    super::super::place_delegation(founder, moot, subject, 15, 20, Some(900)).unwrap()
}
