use super::*;
use gemot::moot::delegation::MootDelegationEvent;
use stickleback::{SigningRefusal, WriterKey};

pub(super) struct PlaceSigner<'a> {
    identity: &'a dyn crate::place::lanes::PlaceIdentity,
    persona: identity::PersonaId,
    label: String,
    public: [u8; 32],
}

impl<'a> PlaceSigner<'a> {
    pub(super) fn new(
        identity: &'a dyn crate::place::lanes::PlaceIdentity,
        moot: [u8; 32],
    ) -> Result<Self, String> {
        let persona = identity::PersonaId::for_master(&identity.persona_public_key().to_bytes());
        let label = crate::place::lanes::transport_label(moot);
        let public = identity.machine_keys().author_public_key(persona, label.as_bytes())
            .map_err(|e| e.to_string())?.to_bytes();
        Ok(Self { identity, persona, label, public })
    }
}

impl WriterKey for PlaceSigner<'_> {
    fn public_key(&self) -> [u8; 32] { self.public }
    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal> {
        self.identity.machine_keys().author_sign(self.persona, self.label.as_bytes(), bytes)
            .map(|sig| sig.to_bytes()).map_err(|e| SigningRefusal::Refused(e.to_string()))
    }
}

pub(super) fn grant(
    signer: &dyn WriterKey,
    moot: [u8; 32],
    subject: [u8; 32],
    now: u64,
    expires: Option<u64>,
) -> Result<MootDelegationEvent, String> {
    MootDelegationEvent::issue_as(signer, certificate(
        signer.public_key(), moot, subject, now, now, expires,
    )).map_err(|e| format!("sign place delegation: {e}"))
}

#[cfg(test)]
pub fn place_delegation(
    issuer: &dyn IdentityProvider,
    moot: [u8; 32],
    subject: [u8; 32],
    issued_at_ms: u64,
    not_before_ms: u64,
    expires_at_ms: Option<u64>,
) -> Result<SignedDelegationCertificate, String> {
    SignedDelegationCertificate::issue(
        &ProviderRef(issuer),
        certificate(issuer.master_public_key().to_bytes(), moot, subject, issued_at_ms, not_before_ms, expires_at_ms),
    )
    .map_err(|error| format!("issue place delegation: {error}"))
}

fn certificate(
    issuer: [u8; 32],
    moot: [u8; 32],
    subject: [u8; 32],
    issued_at_ms: u64,
    not_before_ms: u64,
    expires_at_ms: Option<u64>,
) -> DelegationCertificate {
    let mut nonce_input = Vec::with_capacity(64);
    nonce_input.extend_from_slice(&moot);
    nonce_input.extend_from_slice(&subject);
    let nonce = place_tag(
        b"turnstone.place.delegation.v1/",
        *blake3::hash(&nonce_input).as_bytes(),
    );
    DelegationCertificate::new(
        DelegationParent::Root(root_grant_id(moot)), issuer, subject, place_scope(moot),
        issued_at_ms, not_before_ms, expires_at_ms, 0, nonce,
    )
}
