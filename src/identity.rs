// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The profile's root identity: whose authority every participant grant descends
//! from.
//!
//! The capability-model round ruled (OQ2, 2026-07-24) that the user is a **root
//! subject**, not an implicit infinite authority, and that the root is a
//! personae identity rather than a placeholder constant. Install is an
//! attenuating delegation signed by this key; uninstall revokes it.
//!
//! ## Where the key lives
//!
//! **With the configured custodian.** Turnstone opens no vault, storage or
//! wallet (dramatis repo plan, D5). It reaches the current profile root through
//! Djinn's Graphshell custody route as the `turnstone` app. Djinn brokers the
//! route; the configured custodian owns and releases the root material.
//!
//! - Root-level acts happen inside the configured custodian (D11): an install or endpoint
//!   delegation is signed there through [`RootIdentity::issue_certificate`].
//! - The derived keys Turnstone needs continuously (place transports and
//!   sealing, Commons and Gemot writers, Gemini client identities, the
//!   projection endpoint) are released by djinn under its policy and dropped
//!   when the vault locks.
//! - With the route unavailable or custody locked, private identity access is
//!   **pending** (D12). The shell retries bounded connections on a cancellable
//!   background task and adopts only a fresh binding for the expected profile
//!   and root. Already-public browser state remains available.

use std::sync::Arc;

use castellan_client::custody_identity::CustodyIdentity;
use identity::delegation::DelegationError;
use identity::{Ed25519Keypair, Ed25519PublicKey, IdentityError, IdentityProvider};
use insigne::DerivedKeyAttestation;
use insigne::delegation::{DelegationCertificate, SignedDelegationCertificate};

/// The name Turnstone is admitted to djinn's custody route under.
pub const CUSTODY_APP: &str = "turnstone";

/// The salt of the key an associated-tier clip edition is signed under.
const CLIP_EDITION_SALT_TEXT: &str = "turnstone.clip-edition.v1";
pub(crate) const DOCUMENT_SALT: &str = "turnstone.document-retention.v1";

/// The resident inference lane's route, named without the optional
/// `inference` feature's dependency.
const INFERENCE_ASK_ROUTE: &str = "inference.ask";

/// What Turnstone declares to Djinn on every door connection: the resident
/// routes it opens, and the custody calls and persona salts it needs. The
/// resident owner's grant decides what Turnstone receives; anything not named
/// here is refused. A salt under `secrets` is released as its bytes alone;
/// one under `acts` is signed or attested with in custody (persona document
/// D92, D93).
pub fn app_declaration() -> ostiary::declaration::AppDeclaration {
    use ostiary::declaration::{
        AppDeclaration, CustodyOperation, CustodyUse, NamePattern, SaltPattern, SaltUse,
    };
    let prefix = |text: &str| SaltUse::persona(SaltPattern::Prefix(text.into()));
    let scope = |domain: &str| SaltUse::persona(SaltPattern::DelegationScope(domain.into()));
    AppDeclaration {
        routes: vec![
            NamePattern::exact(castellan_client::custody::CUSTODY_ROUTE),
            NamePattern::exact(ostiary::app_admission::APP_IDENTITY_ROUTE),
            NamePattern::exact("knot"),
            NamePattern::prefix("mere/"),
            NamePattern::prefix("coop/"),
            // The resident inference lane (`INFERENCE_ASK_ROUTE`).
            NamePattern::exact(INFERENCE_ASK_ROUTE),
        ],
        offers: Vec::new(),
        custody: CustodyUse {
            operations: [
                CustodyOperation::Status,
                CustodyOperation::WatchLock,
                CustodyOperation::Release,
                CustodyOperation::Attest,
                CustodyOperation::Sign,
                CustodyOperation::Payload,
                // An invited graph's carrier is this device's, listed in its
                // documents under co-op's label (dramatis persona document D94).
                CustodyOperation::DeviceCarrierKey,
                CustodyOperation::Documents,
                CustodyOperation::PublishDeviceEntries,
            ]
            .into(),
            // A place's transport and a graph's Reticulum destination are
            // this device's carriers per place (D96).
            device_labels: vec![
                NamePattern::exact(graphshell_host::coop::LABEL),
                NamePattern::prefix("place-"),
                NamePattern::prefix("reticulum-"),
                // RETICULUM_NOISE_LABEL: a Reticulum contact's Noise key, listed (D101).
                NamePattern::exact("reticulum"),
                // Knot's KNOT_READER_CARRIER_LABEL: private shares are issued to it (D100).
                NamePattern::exact("knot-reader"),
            ],
            secrets: vec![
                // A place's sealed store.
                prefix("turnstone.place.secrets.v1/"),
                // Capsule-scoped Gemini client identities.
                prefix("personae/gemini-client-identity/v1/"),
            ],
            // Signed or attested with in custody, never released (D92).
            acts: vec![
                // A place's founding key and its members-only catalogue ids.
                prefix("turnstone.place.founding.v1/"),
                prefix("turnstone.place.protected-catalogue-id.v1/"),
                // The shared-place writers Turnstone authors under.
                prefix("mere.gemot.membership.v1/"),
                prefix("mere.gemot.objects.v1/"),
                prefix("gemot/catalogue-advertisement/v1/"),
                prefix("mere.commons.writer.v1/"),
                prefix("mere.commons.chat.writer.v1/"),
                prefix("stickleback/group-key-writer/v1/"),
                prefix("stickleback/group-prekey-identity/v1"),
                // Delegations issued through a provider sign with their scope
                // key: a Moot's, Knot's shares, and a place's Graphshell guests.
                scope("moot"),
                scope("mere.knot"),
                scope("mere.graphshell"),
                // The key an associated-tier clip edition is signed under.
                SaltUse::persona(SaltPattern::Exact(CLIP_EDITION_SALT_TEXT.into())),
                SaltUse::persona(SaltPattern::Exact(DOCUMENT_SALT.into())),
                #[cfg(feature = "authoring")]
                prefix(pandect::document::review::signed::CUSTODY_SALT_PREFIX),
                // A projection endpoint's per-session subject.
                prefix("turnstone/projection-endpoint/"),
            ],
            ..CustodyUse::default()
        },
    }
}

/// Nonsecret profile and root-key identity used to match a fresh binding.
pub type CustodyPrincipal = (identity::ProfileId, [u8; 32]);

/// The persona Turnstone speaks as.
pub enum RootIdentity {
    /// The persona djinn holds (the only production face).
    Custody(CustodyIdentity),
    /// A test fixture's in-memory root.
    #[cfg(test)]
    Local(identity::InMemoryProvider),
}

impl RootIdentity {
    /// What protects the key, for the boot log and any settings row.
    pub fn description(&self) -> String {
        match self {
            RootIdentity::Custody(custody) => custody.protection(),
            #[cfg(test)]
            RootIdentity::Local(_) => "test fixture (in memory)".to_string(),
        }
    }

    /// Sign a delegation as this root. Inside djinn for the real persona:
    /// the scope's signing key never reaches Turnstone (D11).
    pub fn issue_certificate(
        &self,
        certificate: DelegationCertificate,
    ) -> Result<SignedDelegationCertificate, DelegationError> {
        match self {
            RootIdentity::Custody(custody) => custody.issue_certificate(certificate),
            #[cfg(test)]
            RootIdentity::Local(provider) => {
                use identity::delegation::Issue as _;
                SignedDelegationCertificate::issue(provider, certificate)
            },
        }
    }

    fn provider(&self) -> &dyn IdentityProvider {
        match self {
            RootIdentity::Custody(custody) => custody,
            #[cfg(test)]
            RootIdentity::Local(provider) => provider,
        }
    }
}

impl IdentityProvider for RootIdentity {
    fn master_public_key(&self) -> Ed25519PublicKey {
        self.provider().master_public_key()
    }

    fn derive_keypair(&self, salt: &[u8]) -> Result<Ed25519Keypair, IdentityError> {
        self.provider().derive_keypair(salt)
    }

    fn attest_derived_key(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, IdentityError> {
        self.provider().attest_derived_key(salt)
    }

    // Forwarded so custody signs and releases secrets where it keeps the
    // keys; the defaults would ask it for a keypair (persona document D92).
    fn derived_public_key(&self, salt: &[u8]) -> Result<Ed25519PublicKey, IdentityError> {
        self.provider().derived_public_key(salt)
    }

    fn sign_derived(&self, salt: &[u8], message: &[u8]) -> Result<([u8; 32], [u8; 64]), IdentityError> {
        self.provider().sign_derived(salt, message)
    }

    fn derive_secret(&self, salt: &[u8]) -> Result<zeroize::Zeroizing<[u8; 32]>, IdentityError> {
        self.provider().derive_secret(salt)
    }
}

impl RootIdentity {
    /// This local observation only detects lock/loss transitions since the
    /// custody route was bound. It is never authorization by itself.
    pub fn custody_epoch(&self) -> Option<u64> {
        match self {
            Self::Custody(custody) => custody.custody_epoch(),
            #[cfg(test)]
            Self::Local(_) => Some(1),
        }
    }

    /// Return the stable principal identity used to match a fresh connection
    /// after lock. It contains no private key material.
    pub fn custody_principal(&self) -> Option<CustodyPrincipal> {
        match self {
            Self::Custody(custody) => Some((
                custody.profile()?.clone(),
                self.master_public_key().to_bytes(),
            )),
            #[cfg(test)]
            Self::Local(_) => None,
        }
    }

    /// A bounded fresh status must still name the originally connected
    /// profile and master, with the same observed custody epoch throughout.
    pub fn custody_binding_current(&self) -> bool {
        use identity::IdentityProvider as _;
        match self {
            Self::Custody(custody) => {
                let Some(before) = custody.custody_epoch() else {
                    return false;
                };
                let Ok(status) = custody.status_timeout(std::time::Duration::from_secs(2)) else {
                    return false;
                };
                status.lock == dramatis::view::VaultLockView::Unlocked
                    && custody
                        .connected_status()
                        .custody_epoch
                        .as_ref()
                        .is_some_and(|epoch| epoch.valid())
                    && status.custody_epoch == custody.connected_status().custody_epoch
                    && custody.profile().is_some()
                    && status.profile.as_ref() == custody.profile()
                    && status.persona_public_key == Some(custody.master_public_key().to_bytes())
                    && custody.custody_epoch() == Some(before)
            },
            #[cfg(test)]
            Self::Local(_) => true,
        }
    }
}

/// Used only by the cancellable background binding task. No key or passphrase
/// is read here, and the fresh connection has one deadline for its handshake.
/// `device_label` is the settings' name for this machine (D97).
pub fn bind_timeout(
    timeout: std::time::Duration,
    device_label: Option<String>,
) -> Option<Arc<RootIdentity>> {
    castellan_client::custody_identity::CustodyIdentity::connect_declared_timeout(
        CUSTODY_APP,
        app_declaration(),
        timeout,
    )
    .ok()
    .map(|identity| Arc::new(RootIdentity::Custody(identity.with_device_label(device_label))))
}

/// The custodian performs each operation. This adapter holds no epoch key.
impl eidetic::PayloadSealer for RootIdentity {
    fn seal(
        &self,
        hash: &eidetic::Hash,
        bytes: &[u8],
    ) -> eidetic::Result<(Vec<u8>, eidetic::SealedBlobRef)> {
        match self {
            Self::Custody(custody) => eidetic::PayloadSealer::seal(custody, hash, bytes),
            #[cfg(test)]
            Self::Local(_) => Err(eidetic::Error::new(
                "the local identity fixture has no wallet epoch; inject a sealer",
            )),
        }
    }
    fn unseal(
        &self,
        hash: &eidetic::Hash,
        marker: &eidetic::SealedBlobRef,
        bytes: &[u8],
    ) -> eidetic::Result<Vec<u8>> {
        match self {
            Self::Custody(custody) => eidetic::PayloadSealer::unseal(custody, hash, marker, bytes),
            #[cfg(test)]
            Self::Local(_) => Err(eidetic::Error::new(
                "the local identity fixture has no wallet epoch; inject a sealer",
            )),
        }
    }
}

/// Synchronous identity fixture helper. Production uses the shell's bounded
/// background connection so no custody RPC runs on the UI thread.
#[cfg(test)]
pub fn bind() -> Option<Arc<RootIdentity>> {
    match CustodyIdentity::connect(CUSTODY_APP) {
        Ok(custody) => {
            let root = RootIdentity::Custody(custody);
            tracing::info!(protection = %root.description(), "profile identity (djinn)");
            Some(Arc::new(root))
        },
        Err(error) if error.is_pending() => {
            tracing::warn!(%error, "profile identity pending: djinn is absent or locked");
            None
        },
        Err(error) => {
            tracing::warn!(%error, "profile identity pending: djinn refused the custody route");
            None
        },
    }
}

/// The refusal every identity-bound act gives while the identity is pending.
pub const PENDING: &str =
    "the profile identity is pending: djinn is not running or the vault is locked";

/// The root subject: the master public key every participant grant descends from.
pub fn root_subject(provider: &impl IdentityProvider) -> servitor::Subject {
    servitor::Subject::new(provider.master_public_key().to_bytes())
}

#[cfg(test)]
impl RootIdentity {
    /// A fixture root from a seed.
    pub fn from_seed(seed: [u8; 32]) -> Self {
        RootIdentity::Local(identity::InMemoryProvider::from_seed(seed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declaration_is_bounded_and_names_what_turnstone_opens() {
        use ostiary::app_admission::AppRouteId;
        let declaration = app_declaration();
        assert!(declaration.validate().is_ok());
        for route in ["custody", "identity", "knot", "inference.ask"] {
            assert!(declaration.declares_route(&AppRouteId::new(route).unwrap()), "{route}");
        }
        assert!(!declaration.declares_route(&AppRouteId::new("reservoir").unwrap()));
        assert!(declaration.custody.epoch.is_empty(), "Turnstone asks for no epoch keys");
        let named = |uses: &[ostiary::declaration::SaltUse], prefix: &str| {
            uses.iter().any(|use_| use_.name == ostiary::declaration::SaltPattern::Prefix(prefix.into()))
        };
        for prefix in ["mere.gemot.objects.v1/", "gemot/catalogue-advertisement/v1/", "turnstone.place.founding.v1/"] {
            assert!(named(&declaration.custody.acts, prefix), "missing signing namespace {prefix}");
        }
        assert!(named(&declaration.custody.secrets, "turnstone.place.secrets.v1/"));
        assert!(declaration.custody.secrets.iter().all(|secret| !declaration.custody.acts.contains(secret)));

    }

    #[cfg(feature = "inference")]
    #[test]
    fn the_inference_route_matches_distillery() {
        assert_eq!(INFERENCE_ASK_ROUTE, distillery::inference_protocol::INFERENCE_ASK_ROUTE);
    }

    #[test]
    fn a_fixture_root_speaks_as_its_seed() {
        let root = RootIdentity::from_seed([3; 32]);
        assert_eq!(
            root_subject(&root),
            root_subject(&identity::InMemoryProvider::from_seed([3; 32]))
        );
    }
}

/// Clip editions sign under the tier the publisher chose (release log D3).
#[cfg(feature = "authoring")]
impl crate::knot_authoring::ClipKeySource for RootIdentity {
    fn clip_public(&self, tier: identity::KeyTier) -> Result<[u8; 32], String> {
        clip_tier(tier)?;
        (self.derived_public_key(CLIP_EDITION_SALT_TEXT.as_bytes()))
            .map(|key| key.to_bytes())
            .map_err(|e| e.to_string())
    }

    fn clip_sign(&self, tier: identity::KeyTier, bytes: &[u8]) -> Result<[u8; 64], String> {
        clip_tier(tier)?;
        (self.sign_derived(CLIP_EDITION_SALT_TEXT.as_bytes(), bytes))
            .map(|(_, signature)| signature)
            .map_err(|e| e.to_string())
    }
}

/// The tier a persona signs clips at: the associated tier, its key signed
/// with in custody.
#[cfg(feature = "authoring")]
fn clip_tier(tier: identity::KeyTier) -> Result<(), String> {
    match tier {
        identity::KeyTier::Associated => Ok(()),
        // The custodian mints and holds these (djinn-custodian's
        // `unassociated` operation), but the app door has no call for them
        // yet, so a default-tier clip stays unsigned rather than falling
        // back to a key that links to the persona.
        identity::KeyTier::Unassociated => {
            Err("the custodian's unassociated key route is not open to apps yet".into())
        },
        identity::KeyTier::Device => Err("a clip is signed at the associated or unassociated tier".into()),
    }
}
