use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use castellan_client::custody::SharedKeyAct;
use identity::IdentityProvider;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use serde::{Deserialize, Serialize};

use crate::identity::RootIdentity;

#[path = "gemini_identity/import.rs"]
mod import;
pub(crate) use import::pick_login;

#[cfg(test)]
#[path = "gemini_identity/joined.rs"]
mod joined;

const FORMAT_VERSION: u16 = 1;
const FILE_NAME: &str = "gemini_identities.json";
const SALT_DOMAIN: &[u8] = b"personae/gemini-client-identity/v1/";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Binding {
    persona: [u8; 32],
    origin: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiIdentityBindings {
    #[serde(default = "format_version")]
    version: u16,
    #[serde(default)]
    bindings: BTreeSet<Binding>,
    /// Capsules whose logins were put to the person since the app started.
    #[serde(skip)]
    asked: BTreeSet<Binding>,
}

/// The logins held for one capsule after two machines each made one while apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginChoice {
    pub origin: String,
    pub in_use: [u8; 32],
    pub others: Vec<[u8; 32]>,
}

impl Default for GeminiIdentityBindings {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            bindings: BTreeSet::new(),
            asked: BTreeSet::new(),
        }
    }
}

fn format_version() -> u16 {
    FORMAT_VERSION
}

impl GeminiIdentityBindings {
    pub fn load(data_root: &Path) -> Self {
        let path = bindings_path(data_root);
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(bindings) if bindings.version == FORMAT_VERSION => bindings,
            Ok(_) => {
                tracing::warn!(path = ?path, "unsupported Gemini identity binding version");
                Self::default()
            },
            Err(error) => {
                tracing::warn!(%error, path = ?path, "failed to read Gemini identity bindings");
                Self::default()
            },
        }
    }

    pub fn save(&self, data_root: &Path) -> io::Result<()> {
        std::fs::create_dir_all(data_root)?;
        let target = bindings_path(data_root);
        let temporary = target.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        if let Err(error) = (|| -> io::Result<()> {
            std::fs::write(&temporary, bytes)?;
            if target.exists() {
                std::fs::remove_file(&target)?;
            }
            std::fs::rename(&temporary, &target)
        })() {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    }

    /// Records the person's approval of a login for this capsule. A machine that has
    /// not been passed the capsule's key makes it here, since every machine of the
    /// persona uses the same one (machine joining D18).
    pub fn bind(&mut self, root: &RootIdentity, capsule_url: &str) -> Result<String, String> {
        let origin = capsule_origin(capsule_url)?;
        root.shared_key(&salt(&origin), SharedKeyAct::Make)
            .map_err(|error| format!("make the Gemini identity's key: {error}"))?;
        self.record(root, origin)
    }

    pub(crate) fn import_login(
        &mut self,
        root: &RootIdentity,
        capsule_url: &str,
        login: castellan_client::custody::GeminiLogin,
    ) -> Result<String, String> {
        let origin = capsule_origin(capsule_url)?;
        root.shared_key(&salt(&origin), SharedKeyAct::BringLogin { login })
            .map_err(|error| format!("import the Gemini login: {error}"))?;
        self.record(root, origin)
    }

    fn record(&mut self, root: &RootIdentity, origin: String) -> Result<String, String> {
        self.bindings.insert(Binding {
            persona: root.persona_public_key().to_bytes(),
            origin: origin.clone(),
        });
        Ok(origin)
    }

    pub fn identity_for(
        &self,
        root: &RootIdentity,
        capsule_url: &str,
    ) -> Result<Option<fetch::GeminiClientIdentity>, String> {
        // The page loader asks about every protocol. Only capsule requests
        // can carry this credential, even for the same host and port.
        if !capsule_url.split_once(':').is_some_and(|(scheme, _)| {
            scheme.eq_ignore_ascii_case("gemini") || scheme.eq_ignore_ascii_case("titan")
        }) {
            return Ok(None);
        }
        let origin = capsule_origin(capsule_url)?;
        let binding = Binding {
            persona: root.persona_public_key().to_bytes(),
            origin: origin.clone(),
        };
        if !self.bindings.contains(&binding) {
            return Ok(None);
        }
        let opened = root.shared_key(&salt(&origin), SharedKeyAct::OpenLogin)
            .map_err(|error| format!("open the Gemini login: {error}"))?;
        if let Some(mut pair) = opened.login {
            return fetch::GeminiClientIdentity::new(
                &origin, std::mem::take(&mut pair.certificate), std::mem::take(&mut pair.pkcs8),
            ).map(Some);
        }
        mint_identity(root, &origin).map(Some)
    }

    /// Has custody keep the key of every login approved here, so that its copy reaches
    /// the persona's other machines. On the main machine a key is kept when first asked
    /// for; one approved before machines could join has not been asked for since.
    pub fn pass_on(&self, root: &RootIdentity) {
        let persona = root.persona_public_key().to_bytes();
        for binding in self.bindings.iter().filter(|binding| binding.persona == persona) {
            if let Err(error) = root.shared_key(&salt(&binding.origin), SharedKeyAct::Look) {
                tracing::debug!(%error, origin = %binding.origin, "custody did not look up a login's key");
            }
        }
    }

    /// The choice to put to the person for this capsule, once since the app started
    /// (machine joining D25). None while the capsule has one login.
    pub fn login_choice(&mut self, root: &RootIdentity, capsule_url: &str) -> Option<LoginChoice> {
        let origin = capsule_origin(capsule_url).ok()?;
        let binding = Binding {
            persona: root.persona_public_key().to_bytes(),
            origin: origin.clone(),
        };
        if !self.bindings.contains(&binding) || self.asked.contains(&binding) {
            return None;
        }
        let held = root.shared_key(&salt(&origin), SharedKeyAct::Look).ok()?;
        let in_use = held.public_key.filter(|_| !held.rivals.is_empty())?;
        self.asked.insert(binding);
        Some(LoginChoice {
            origin,
            in_use,
            others: held.rivals,
        })
    }

    /// Keeps one of a capsule's logins on every machine; custody forgets the rest.
    pub fn keep_login(&self, root: &RootIdentity, origin: &str, public_key: [u8; 32]) -> Result<(), String> {
        root.shared_key(&salt(origin), SharedKeyAct::Choose { public_key })
            .map(drop)
            .map_err(|error| format!("keep the Gemini login: {error}"))
    }

    #[cfg(test)]
    fn contains(&self, root: &RootIdentity, capsule_url: &str) -> bool {
        self.identity_for(root, capsule_url)
            .is_ok_and(|identity| identity.is_some())
    }
}

fn salt(origin: &str) -> Vec<u8> {
    [SALT_DOMAIN, origin.as_bytes()].concat()
}

pub fn capsule_origin(raw: &str) -> Result<String, String> {
    let url = url::Url::parse(raw).map_err(|error| error.to_string())?;
    if !matches!(url.scheme(), "gemini" | "titan") {
        return Err(
            "client identities are only valid for gemini:// or titan:// capsules".to_string(),
        );
    }
    let host = url
        .host_str()
        .ok_or_else(|| "Gemini capsule has no host".to_string())?
        .to_ascii_lowercase();
    let host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };
    Ok(match url.port().unwrap_or(1965) {
        1965 => format!("gemini://{host}"),
        port => format!("gemini://{host}:{port}"),
    })
}

fn mint_identity(
    provider: &dyn IdentityProvider,
    origin: &str,
) -> Result<fetch::GeminiClientIdentity, String> {
    let seed = provider
        .derive_secret(&salt(origin))
        .map_err(|error| format!("derive Gemini identity: {error}"))?;
    let mut pkcs8 = ed25519_pkcs8_der(&seed);
    drop(seed);
    let key_pair = KeyPair::try_from(pkcs8.as_slice())
        .map_err(|error| format!("import Gemini identity key: {error}"))?;
    pkcs8.fill(0);

    let mut params = CertificateParams::new(Vec::<String>::new())
        .map_err(|error| format!("Gemini certificate parameters: {error}"))?;
    let mut distinguished_name = DistinguishedName::new();
    distinguished_name.push(
        DnType::CommonName,
        format!("Turnstone identity for {origin}"),
    );
    params.distinguished_name = distinguished_name;
    params.not_before = rcgen::date_time_ymd(2024, 1, 1);
    params.not_after = rcgen::date_time_ymd(2099, 12, 31);
    params.serial_number = Some(rcgen::SerialNumber::from(1u64));
    let certificate = params
        .self_signed(&key_pair)
        .map_err(|error| format!("mint Gemini client certificate: {error}"))?;
    fetch::GeminiClientIdentity::new(origin, certificate.der().to_vec(), key_pair.serialize_der())
}

fn ed25519_pkcs8_der(seed: &[u8; 32]) -> Vec<u8> {
    const PREFIX: [u8; 16] = [
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    [PREFIX.as_slice(), seed].concat()
}

fn bindings_path(data_root: &Path) -> PathBuf {
    data_root.join(FILE_NAME)
}

impl crate::app::App {
    pub(crate) fn gemini_identity_for(
        &self,
        url: &str,
    ) -> Result<Option<fetch::GeminiClientIdentity>, String> {
        match &self.identity {
            Some(root) => self.gemini_identities.identity_for(root.as_ref(), url),
            None => Ok(None),
        }
    }

    pub(crate) fn fetch_page_effect(
        &mut self,
        node: uuid::Uuid,
        url: String,
        owner_url: String,
        visit: fetch::Visit,
    ) -> crate::action::Effect {
        let request = fetch::next_fetch_request_id();
        let supersedes = self.content.begin_fetch(node, request);
        let identity = match self.gemini_identity_for(&url) {
            Ok(identity) => identity,
            Err(error) => {
                tracing::warn!(%error, "failed to project Gemini client identity");
                None
            },
        };
        let asker = self.page_askers.of(node, &url);
        crate::action::Effect::FetchPage {
            request,
            supersedes,
            node,
            url,
            owner_url,
            identity,
            visit,
            asker,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_is_stable_per_persona_and_unlinkable_across_capsules() {
        let provider = RootIdentity::from_seed([0x41; 32]);
        let a1 = mint_identity(&provider, "gemini://a.example").unwrap();
        let a2 = mint_identity(&provider, "gemini://a.example").unwrap();
        let b = mint_identity(&provider, "gemini://b.example").unwrap();
        assert_eq!(a1.certificate_der(), a2.certificate_der());
        assert_ne!(a1.certificate_der(), b.certificate_der());
        assert_eq!(a1.origin(), "gemini://a.example");
        assert_eq!(
            capsule_origin("gemini://[::1]:1966/private").unwrap(),
            "gemini://[::1]:1966"
        );
        assert_eq!(
            capsule_origin("titan://a.example/upload").unwrap(),
            "gemini://a.example"
        );
    }

    #[test]
    fn approval_is_persona_and_capsule_scoped_and_persists_without_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let a = RootIdentity::from_seed([0x51; 32]);
        let b = RootIdentity::from_seed([0x52; 32]);
        let mut bindings = GeminiIdentityBindings::default();
        bindings
            .bind(&a, "gemini://capsule.example/account")
            .unwrap();
        assert!(bindings.contains(&a, "gemini://capsule.example/private"));
        assert!(bindings.identity_for(&a, "https://capsule.example:1965/private").unwrap().is_none());
        assert!(bindings.bind(&a, "https://capsule.example:1965/private").is_err());
        assert!(!bindings.contains(&a, "gemini://other.example/"));
        assert!(!bindings.contains(&b, "gemini://capsule.example/"));
        bindings.save(dir.path()).unwrap();

        let bytes = std::fs::read(bindings_path(dir.path())).unwrap();
        assert!(
            !bytes
                .windows(16)
                .any(|window| window == [0x51; 16].as_slice())
        );
        let reopened = GeminiIdentityBindings::load(dir.path());
        assert!(reopened.contains(&a, "gemini://capsule.example/again"));
    }
}
