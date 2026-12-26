use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use block_adapter::{GuestAdapter, GuestEngine};
use graphshell::capsule_applet::{BLOCK_ADAPTER, CapsuleDisclosure, CapsuleMount};
use graphshell::tune_peer::TuneOwner;
use graphshell_host::admission::serves_action;
use graphshell_host::projection_host::{RouteSelector, SelectedRoute};
use insigne::delegation::{
    DelegationRevocation, SignedDelegationCertificate, SignedDelegationRevocation,
};
use notochord::RevocationLedger;
use ostiary::route::ResidentEndpointRoute;
use personae::delegation::Issue;
use personae::{IdentityProvider, InMemoryProvider};

const DOCUMENT: &str = "graphshell:fixture/woodshed-tune";

#[derive(Default)]
pub struct Files {
    pub pack: PathBuf,
    pub component: PathBuf,
    pub tune: PathBuf,
    pub owner: String,
}

type Withdrawal = (Arc<RwLock<RevocationLedger>>, Arc<InMemoryProvider>);

#[derive(Clone)]
pub struct Shown {
    pub owner: TuneOwner,
    admitted: Arc<Mutex<Vec<SignedDelegationCertificate>>>,
    withdrawal: Arc<Mutex<Option<Withdrawal>>>,
}

impl Shown {
    pub fn open(files: &Files, epoch: u64) -> Result<Self, String> {
        let read = |path: &PathBuf| {
            std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
        };
        let (pack, component) = (read(&files.pack)?, read(&files.component)?);
        let address = eidetic::ManifestId::of_blob(&pack).0.to_hex();
        let disclosure = CapsuleDisclosure {
            moot: "local-files".into(),
            collection: "block adapters on this computer".into(),
            revision: address.clone(),
            capsules: vec![],
        };
        let mut mount = CapsuleMount::review(&pack, &address, &component, disclosure)?;
        mount.approve(vec![BLOCK_ADAPTER.into()])?;
        let engine = GuestEngine::new()?;
        let adapter = GuestAdapter::attach(&engine, &component, &mount.granted())?;
        let name = if files.owner.is_empty() {
            "this computer"
        } else {
            &files.owner
        };
        Ok(Self {
            owner: TuneOwner::open(&files.tune, DOCUMENT, name, Box::new(adapter), epoch)?,
            admitted: Arc::default(),
            withdrawal: Arc::default(),
        })
    }

    pub fn nudge(&self) -> Result<u64, &'static str> {
        self.owner.write("write-notation").map_err(|error| {
            eprintln!("[nudge] {error}");
            "the tune could not be changed"
        })
    }

    /// Serves the tune, and remembers each certificate it was opened with.
    pub fn selector(&self, route: ResidentEndpointRoute) -> RouteSelector {
        let admitted = self.admitted.clone();
        Arc::new(move |principal, chain| {
            if !serves_action(principal) {
                return Err("this grant does not cover the tune".into());
            }
            let mut admitted = admitted.lock().expect("no panic holds this lock");
            for certificate in chain {
                if !admitted
                    .iter()
                    .any(|known| known.certificate.id() == certificate.certificate.id())
                {
                    admitted.push(certificate.clone());
                }
            }
            Ok(SelectedRoute {
                route: route.clone(),
                application: None,
            })
        })
    }

    pub fn withdraw_from(
        &self,
        ledger: Arc<RwLock<RevocationLedger>>,
        provider: Arc<InMemoryProvider>,
    ) {
        *self.withdrawal.lock().expect("no panic holds this lock") = Some((ledger, provider));
    }

    pub fn answer(&self, method: &str, path: &str) -> Option<String> {
        match (method, path) {
            ("GET", "/tune") => {
                let (revision, fingerprint) = self.owner.state();
                Some(format!("{revision} {fingerprint}"))
            },
            ("POST", "/withdraw") => Some(match self.withdraw() {
                Ok(count) => format!("withdrawn {count}"),
                Err(error) => format!("not withdrawn: {error}"),
            }),
            _ => None,
        }
    }

    fn withdraw(&self) -> Result<usize, String> {
        let withdrawal = self.withdrawal.lock().expect("no panic holds this lock");
        let (ledger, provider) = withdrawal.as_ref().ok_or("no peer can be admitted yet")?;
        let admitted = self.admitted.lock().expect("no panic holds this lock");
        for (index, held) in admitted.iter().enumerate() {
            let mut nonce = [0; 32];
            nonce[..8].copy_from_slice(&(index as u64 + 1).to_le_bytes());
            let withdrawn = SignedDelegationRevocation::issue(
                provider.as_ref(),
                DelegationRevocation::new(
                    held.certificate.id(),
                    provider.master_public_key().to_bytes(),
                    held.certificate.scope.clone(),
                    super::now_ms(),
                    nonce,
                ),
            )
            .map_err(|error| error.to_string())?;
            let checked = withdrawn.check().map_err(|error| error.to_string())?;
            ledger
                .write()
                .expect("no panic holds this lock")
                .fold(checked);
        }
        Ok(admitted.len())
    }
}
