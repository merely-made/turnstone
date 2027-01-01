use std::sync::Arc;

use castellan_client::custody::{SharedKeyAct, SharedKeyState};
use castellan_client::custody_identity::CustodyIdentity;
#[cfg(feature = "authoring")]
use identity::PersonaId;
use identity::delegation::DelegationError;
use identity::{Ed25519Keypair, Ed25519PublicKey, IdentityError, IdentityProvider};
use insigne::DerivedKeyAttestation;
use insigne::delegation::{DelegationCertificate, SignedDelegationCertificate};

pub const CUSTODY_APP: &str = "turnstone";

/// These two stores belong to this device. Shared keys and public signatures never use this path.
fn local_place_store(salt: &[u8]) -> bool {
    [b"turnstone.place.secrets.v1/".as_slice(), b"turnstone.place.kept-version.store/v1\0"]
        .iter()
        .any(|prefix| salt.strip_prefix(*prefix).is_some_and(|id| id.len() == 32))
}

const CLIP_EDITION_SALT_TEXT: &str = "turnstone.clip-edition.v1";

const INFERENCE_ASK_ROUTE: &str = "inference.ask";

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
            #[cfg(feature = "authoring")]
            NamePattern::prefix("knot/"),
            NamePattern::prefix("mere/"),
            NamePattern::exact("reservoir"),
            NamePattern::prefix("coop/"),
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
                CustodyOperation::DeviceCarrierKey,
                CustodyOperation::DeviceAgreementKey,
                CustodyOperation::DeviceAuthorKey,
                CustodyOperation::DeviceAuthorSign,
                CustodyOperation::Documents,
                CustodyOperation::PublishDeviceEntries,
                CustodyOperation::UnassociatedKey,
                CustodyOperation::UnassociatedSign,
            ]
            .into(),
            device_labels: vec![
                NamePattern::exact(graphshell_host::coop::LABEL),
                NamePattern::prefix("place-"),
                NamePattern::prefix("reticulum-"),
                NamePattern::exact("reticulum"),
                NamePattern::exact("knot-reader"),
                NamePattern::exact(knot_versions::SIGNING_LABEL),
                #[cfg(feature = "authoring")]
                NamePattern::exact(gemot_site::named::READER_LABEL),
            ],
            secrets: vec![
                prefix("turnstone.place.secrets.v1/"),
                prefix("turnstone.place.kept-version.store/v1"),
                prefix("personae/gemini-client-identity/v1/"),
            ],
            acts: vec![
                prefix("turnstone.place.founding.v1/"),
                prefix("turnstone.kept-version.artifact/v1"),
                prefix("turnstone.place.protected-catalogue-id.v1/"),
                prefix("mere.gemot.membership.v1/"),
                prefix("mere.gemot.objects.v1/"),
                prefix("gemot/catalogue-advertisement/v1/"),
                prefix("mere.commons.writer.v1/"),
                prefix("mere.commons.chat.writer.v1/"),
                prefix("stickleback/group-key-writer/v1/"),
                prefix("stickleback/group-prekey-identity/v1"),
                scope("moot"),
                scope("mere.knot"),
                scope("mere.graphshell"),
                SaltUse::persona(SaltPattern::Exact(CLIP_EDITION_SALT_TEXT.into())),
                SaltUse::persona(SaltPattern::Exact(knot_versions::SIGNING_SALT.into())),
                #[cfg(feature = "authoring")]
                prefix(pandect::document::review::signed::CUSTODY_SALT_PREFIX),
                prefix("turnstone/projection-endpoint/"),
            ],
            ..CustodyUse::default()
        },
    }
}

pub type CustodyPrincipal = (identity::ProfileId, [u8; 32]);

pub enum RootIdentity {
    Custody(CustodyIdentity),
    #[cfg(test)]
    Local(identity::InMemoryProvider),
}

impl RootIdentity {
    pub fn description(&self) -> String {
        match self {
            RootIdentity::Custody(custody) => custody.protection(),
            #[cfg(test)]
            RootIdentity::Local(_) => "test fixture (in memory)".to_string(),
        }
    }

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

    /// Looks at, makes, brings in or chooses a key that every machine of the persona
    /// uses, such as a site's login (machine joining D18 and D25).
    pub fn shared_key(
        &self,
        salt: &[u8],
        act: SharedKeyAct,
    ) -> Result<SharedKeyState, IdentityError> {
        match self {
            RootIdentity::Custody(custody) => custody.shared_key(salt, act),
            #[cfg(test)]
            RootIdentity::Local(provider) => {
                let public_key = Some(provider.derived_public_key(salt)?.to_bytes());
                let _ = act;
                Ok(SharedKeyState { public_key, rivals: Vec::new(), login: None })
            },
        }
    }
}

impl IdentityProvider for RootIdentity {
    fn master_public_key(&self) -> Ed25519PublicKey {
        self.provider().master_public_key()
    }

    fn persona_public_key(&self) -> Ed25519PublicKey {
        self.provider().persona_public_key()
    }

    fn derive_keypair(&self, salt: &[u8]) -> Result<Ed25519Keypair, IdentityError> {
        self.provider().derive_keypair(salt)
    }

    fn attest_derived_key(&self, salt: &[u8]) -> Result<DerivedKeyAttestation, IdentityError> {
        self.provider().attest_derived_key(salt)
    }

    fn derived_public_key(&self, salt: &[u8]) -> Result<Ed25519PublicKey, IdentityError> {
        self.provider().derived_public_key(salt)
    }

    fn sign_derived(
        &self,
        salt: &[u8],
        message: &[u8],
    ) -> Result<([u8; 32], [u8; 64]), IdentityError> {
        self.provider().sign_derived(salt, message)
    }

    fn derive_secret(&self, salt: &[u8]) -> Result<zeroize::Zeroizing<[u8; 32]>, IdentityError> {
        match self.provider().derive_secret(salt) {
            Err(IdentityError::NoMaster) if local_place_store(salt) => {
                let custody = match self {
                    Self::Custody(custody) => custody,
                    #[cfg(test)]
                    Self::Local(_) => return Err(IdentityError::NoMaster),
                };
                use identity::DeviceKeyProvider as _;
                let persona = identity::PersonaId::for_master(&custody.persona_public_key().to_bytes());
                let label = format!("place-store-{}", blake3::hash(salt).to_hex());
                custody.device_keys(custody.device_label())
                    .agreement_key(persona, label.as_bytes())
                    .map(|key| key.secret())
            },
            result => result,
        }
    }
}

impl RootIdentity {
    pub fn custody_epoch(&self) -> Option<u64> {
        match self {
            Self::Custody(custody) => custody.custody_epoch(),
            #[cfg(test)]
            Self::Local(_) => Some(1),
        }
    }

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
}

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
    .map(|identity| {
        Arc::new(RootIdentity::Custody(
            identity.with_device_label(device_label),
        ))
    })
}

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

pub const PENDING: &str =
    "the profile identity is pending: djinn is not running or the vault is locked";

#[cfg(test)]
pub fn root_subject(provider: &impl IdentityProvider) -> servitor::Subject {
    servitor::Subject::new(provider.master_public_key().to_bytes())
}

#[cfg(test)]
impl RootIdentity {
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
        for route in [
            "custody",
            "identity",
            "knot",
            "inference.ask",
            "reservoir",
            "mere/browsing",
        ] {
            assert!(
                declaration.declares_route(&AppRouteId::new(route).unwrap()),
                "{route}"
            );
        }
        assert!(!declaration.declares_route(&AppRouteId::new("ambient/mere/browsing").unwrap()));
        assert!(
            declaration.custody.epoch.is_empty(),
            "Turnstone asks for no epoch keys"
        );
        let signs = ostiary::declaration::CustodyOperation::DeviceAuthorSign;
        assert!(declaration.custody.operations.contains(&signs));
        assert!(
            (declaration.custody.device_labels.iter())
                .any(|label| label.matches(knot_versions::SIGNING_LABEL)),
            "kept versions are signed with this machine's own key"
        );
        let named = |uses: &[ostiary::declaration::SaltUse], prefix: &str| {
            uses.iter()
                .any(|use_| use_.name == ostiary::declaration::SaltPattern::Prefix(prefix.into()))
        };
        for prefix in [
            "mere.gemot.objects.v1/",
            "gemot/catalogue-advertisement/v1/",
            "turnstone.place.founding.v1/",
        ] {
            assert!(
                named(&declaration.custody.acts, prefix),
                "missing signing namespace {prefix}"
            );
        }
        assert!(named(
            &declaration.custody.secrets,
            "turnstone.place.secrets.v1/"
        ));
        assert!(
            declaration
                .custody
                .secrets
                .iter()
                .all(|secret| !declaration.custody.acts.contains(secret))
        );
    }

    #[cfg(feature = "inference")]
    #[test]
    fn the_inference_route_matches_distillery() {
        assert_eq!(
            INFERENCE_ASK_ROUTE,
            distillery::inference_protocol::INFERENCE_ASK_ROUTE
        );
    }

    #[test]
    fn only_device_local_place_stores_may_use_the_machine_secret() {
        for name in [b"turnstone.place.secrets.v1/".as_slice(), b"turnstone.place.kept-version.store/v1\0"] {
            assert!(local_place_store(&[name, &[1; 32]].concat()));
            assert!(!local_place_store(&[name, &[1; 31]].concat()));
        }
        for name in [b"turnstone.place.founding.v1/".as_slice(), b"turnstone.place.protected-catalogue-id.v1/",
            b"personae/gemini-client-identity/v1/", b"turnstone.kept-version.artifact/v1\0"] {
            assert!(!local_place_store(&[name, &[1; 32]].concat()));
        }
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

#[cfg(feature = "authoring")]
impl crate::knot_authoring::ClipKeySource for RootIdentity {
    fn clip_public(&self, tier: identity::KeyTier) -> Result<[u8; 32], String> {
        match tier {
            identity::KeyTier::Associated => self
                .derived_public_key(CLIP_EDITION_SALT_TEXT.as_bytes())
                .map(|key| key.to_bytes()),
            identity::KeyTier::Unassociated => match self {
                Self::Custody(custody) => custody.unassociated_key(),
                #[cfg(test)]
                Self::Local(_) => return Err(NO_UNASSOCIATED_FIXTURE.into()),
            },
            identity::KeyTier::Device => return Err(NO_DEVICE_CLIPS.into()),
        }
        .map_err(|e| e.to_string())
    }

    fn clip_sign(
        &self,
        tier: identity::KeyTier,
        public: &[u8; 32],
        bytes: &[u8],
    ) -> Result<[u8; 64], String> {
        match tier {
            identity::KeyTier::Associated => self
                .sign_derived(CLIP_EDITION_SALT_TEXT.as_bytes(), bytes)
                .map(|(_, signature)| signature),
            identity::KeyTier::Unassociated => match self {
                Self::Custody(custody) => custody.unassociated_sign(*public, bytes),
                #[cfg(test)]
                Self::Local(_) => return Err(NO_UNASSOCIATED_FIXTURE.into()),
            },
            identity::KeyTier::Device => return Err(NO_DEVICE_CLIPS.into()),
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(feature = "authoring")]
impl RootIdentity {
    /// The first card names this device in the profile. `name` is used only then.
    pub fn key_card(&self, name: Option<String>) -> Result<crate::knot_authoring::KeyCard, String> {
        match self {
            Self::Custody(custody) => {
                let persona = PersonaId::for_master(&custody.persona_public_key().to_bytes());
                let entry = |label: &str, agree: bool| castellan_client::custody::DeviceEntry {
                    label: label.into(),
                    author: false,
                    carrier: !agree,
                    agree,
                    services: Vec::new(),
                };
                let entries = vec![
                    entry(gemot_site::named::READER_LABEL, true),
                    entry(graphshell_host::coop::LABEL, false),
                ];
                let held = custody
                    .publish_device_entries(*persona.as_uuid(), name, entries)
                    .map_err(|error| error.to_string())?;
                let persona = held.persona.ok_or("This profile has no key card yet")?;
                crate::knot_authoring::KeyCard::new(persona, held.devices)
            },
            #[cfg(test)]
            Self::Local(_) => Err("the local identity fixture has no key card".into()),
        }
    }
}

#[cfg(feature = "authoring")]
impl crate::knot_authoring::ReaderKeys for RootIdentity {
    fn card(&self) -> Result<crate::knot_authoring::KeyCard, String> {
        self.key_card(match self {
            Self::Custody(custody) => custody.device_label(),
            #[cfg(test)]
            Self::Local(_) => None,
        })
    }

    fn reader_secret(&self) -> Result<zeroize::Zeroizing<[u8; 32]>, String> {
        match self {
            Self::Custody(custody) => {
                use identity::DeviceKeyProvider as _;
                let persona = PersonaId::for_master(&custody.persona_public_key().to_bytes());
                custody
                    .device_keys(custody.device_label())
                    .agreement_key(persona, gemot_site::named::READER_LABEL.as_bytes())
                    .map(|key| key.secret())
                    .map_err(|error| error.to_string())
            },
            #[cfg(test)]
            Self::Local(_) => Err("the local identity fixture has no key card".into()),
        }
    }
}

#[cfg(feature = "authoring")]
const NO_DEVICE_CLIPS: &str = "a clip is signed at the associated or unassociated tier";
#[cfg(all(test, feature = "authoring"))]
const NO_UNASSOCIATED_FIXTURE: &str = "the local identity fixture holds no unassociated keys";
