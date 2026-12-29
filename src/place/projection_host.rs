use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use ostiary::route::ResidentEndpointRoute;
use graphshell_host::admission::{CONNECT_ACTION, GRAPHSHELL_DOMAIN, PROJECTION_SERVICE};
use graphshell_host::carrier::{admit_place_stream, projection_alpn, projection_policy};
use graphshell_host::endpoint_catalog::ResidentEndpointCatalog;
use graphshell_host::projection_host::ResidentProjectionHost;
use gemot::moot::delegation::MootDelegationEvent;
use stickleback::WriterKey;
use crate::place::lanes::{PlaceIdentity, SessionDirectory, VisitProof};
use insigne::delegation::{
    CapabilityScope, DelegationCertificate, DelegationParent, DelegationRevocation,
    SignedDelegationCertificate, SignedDelegationRevocation,
};
use notochord::{NetworkId, ProfileRef, RevocationLedger, TrustedRoot};
use transport::{IrohTransport, Transport};

use crate::place::PlaceProjectionSnapshot;
use crate::place::worker::{AuthorityClock, PlaceSigner, place_tag, root_grant_id};

pub(crate) const PROJECTION_ROUTE: &str = "knot";

const NOTICE_POLL: Duration = Duration::from_millis(50);

const PROJECTION_PROFILE_ID: &str = "mere.base";

#[derive(Clone, Debug)]
pub(crate) struct ProjectionSetup {
    pub(crate) root: PathBuf,
    pub(crate) max_source_bytes: u64,
    pub(crate) moot: [u8; 32],
    pub(crate) authority: [u8; 32],
    pub(crate) issuer: [u8; 32],
    pub(crate) holder: [u8; 32],
    pub(crate) clock: AuthorityClock,
}

impl ProjectionSetup {
    fn policy(&self) -> notochord::LocalNetworkPolicy {
        projection_policy(
            NetworkId(self.moot),
            vec![TrustedRoot {
                authority: self.authority,
                issuer: self.issuer,
            }],
            vec![projection_profile()],
            None,
        )
    }
}

pub(crate) fn projection_profile() -> ProfileRef {
    ProfileRef {
        id: PROJECTION_PROFILE_ID.into(),
        revision: 1,
    }
}

pub(crate) fn projection_scope(moot: [u8; 32]) -> CapabilityScope {
    CapabilityScope {
        domain: GRAPHSHELL_DOMAIN.into(),
        resource: moot.to_vec(),
        path_prefix: PROJECTION_SERVICE.into(),
        actions: [CONNECT_ACTION.to_string()].into_iter().collect(),
    }
}

pub(crate) fn issue_projection_grant(
    issuer: &dyn PlaceIdentity,
    moot: [u8; 32],
    subject: [u8; 32],
    now_ms: u64,
    expires_at_ms: Option<u64>,
) -> Result<SignedDelegationCertificate, String> {
    let signer = PlaceSigner::new(issuer, moot)?;
    let event = MootDelegationEvent::issue_as(
        &signer,
        projection_grant_certificate(
            signer.public_key(),
            moot,
            subject,
            now_ms,
            expires_at_ms,
        ),
    )
    .map_err(|error| format!("issue projection grant: {error}"))?;
    match event {
        MootDelegationEvent::Issued(grant) => Ok(grant),
        _ => Err("issuer did not return a projection grant".into()),
    }
}

fn projection_grant_certificate(
    issuer: [u8; 32],
    moot: [u8; 32],
    subject: [u8; 32],
    now_ms: u64,
    expires_at_ms: Option<u64>,
) -> DelegationCertificate {
    let mut nonce_input = Vec::with_capacity(64);
    nonce_input.extend_from_slice(&moot);
    nonce_input.extend_from_slice(&subject);
    let nonce = place_tag(
        b"turnstone.place.projection-grant.v1/",
        *blake3::hash(&nonce_input).as_bytes(),
    );
    DelegationCertificate::new(
        DelegationParent::Root(root_grant_id(moot)),
        issuer,
        subject,
        projection_scope(moot),
        now_ms,
        now_ms,
        expires_at_ms,
        1,
        nonce,
    )
}

pub(crate) fn projection_grant_revocation(
    issuer: &dyn PlaceIdentity,
    moot: [u8; 32],
    subject: [u8; 32],
    not_before_ms: u64,
    expires_at_ms: Option<u64>,
    at_ms: u64,
) -> Result<SignedDelegationRevocation, String> {
    let signer = PlaceSigner::new(issuer, moot)?;
    let grant = projection_grant_certificate(
        signer.public_key(),
        moot,
        subject,
        not_before_ms,
        expires_at_ms,
    );
    let id = grant.id();
    let event = MootDelegationEvent::revoke_as(
        &signer,
        DelegationRevocation::new(
            id,
            grant.issuer,
            grant.scope,
            at_ms,
            place_tag(b"turnstone.place.projection-revocation.v1/", id.0),
        ),
    )
    .map_err(|error| format!("revoke projection grant: {error}"))?;
    match event {
        MootDelegationEvent::Revoked(statement) => Ok(statement),
        _ => Err("issuer did not return a projection withdrawal".into()),
    }
}

pub(crate) fn encode_grant(grant: &SignedDelegationCertificate) -> Result<Vec<u8>, String> {
    serde_json::to_vec(grant).map_err(|error| format!("encode projection grant: {error}"))
}

pub(crate) fn decode_grant(bytes: &[u8]) -> Result<SignedDelegationCertificate, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("decode projection grant: {error}"))
}

pub(crate) struct ProjectionServing {
    live: Arc<AtomicU32>,
    refused: Arc<AtomicU64>,
    admitted: Arc<AtomicU64>,
    revocations: Arc<std::sync::RwLock<RevocationLedger>>,
    accept: Option<tokio::task::JoinHandle<()>>,
}

impl ProjectionServing {
    pub(crate) fn start(
        transport: Arc<IrohTransport>,
        handle: &tokio::runtime::Handle,
        setup: &ProjectionSetup,
        directory: SessionDirectory,
        withdrawn: &[SignedDelegationRevocation],
    ) -> Result<Self, String> {
        let root = setup.root.clone();
        let max_source_bytes = setup.max_source_bytes;
        let mut catalog = ResidentEndpointCatalog::new();
        catalog
            .register_resumable_notifying(PROJECTION_ROUTE, "Knot", move |_| {
                knot::KnotEndpoint::open_writable(
                    &root,
                    knot::KnotWriteGrant::new(max_source_bytes),
                )
                .map_err(|error| error.to_string())
            })
            .map_err(|error| format!("register the place vault route: {error}"))?;
        let route = ResidentEndpointRoute::new(PROJECTION_ROUTE, NOTICE_POLL)
            .map_err(|error| format!("configure the place vault route: {error}"))?;
        let policy = setup.policy();
        let mut host = ResidentProjectionHost::new(policy.clone(), route, catalog);
        let revocations = Arc::clone(host.revocations());
        for statement in withdrawn {
            fold_revocation(&revocations, statement)?;
        }

        let live = Arc::new(AtomicU32::new(0));
        let refused = Arc::new(AtomicU64::new(0));
        let admitted = Arc::new(AtomicU64::new(0));
        let clock = setup.clock;
        let (moot, holder, issuer) = (setup.moot, setup.holder, setup.issuer);
        let serving = transport.local_peer_id().to_bytes();
        let task_live = Arc::clone(&live);
        let task_refused = Arc::clone(&refused);
        let task_admitted = Arc::clone(&admitted);
        let accept = handle.spawn(async move {
            loop {
                let accepted = match transport.accept(projection_alpn()).await {
                    Ok(accepted) => accepted,
                    Err(error) => {
                        tracing::debug!(%error, "place projection accept loop ended");
                        break;
                    },
                };
                let now_ms = clock.now_ms();
                let ledger_snapshot = host
                    .revocations()
                    .read()
                    .expect("the revocation ledger lock is never poisoned by this host")
                    .clone();
                let live_sessions = host.live_sessions();
                let (stream, facts) = accepted.into_session();
                let writers = directory.live_snapshot().await.ok();
                let link = writers.as_ref().and_then(|writers| {
                    let local = writers.endpoint(moot, serving).ok()?;
                    if local.master() != &holder
                        || local.key(insigne::document::Role::Author) != Some(&issuer)
                    {
                        return None;
                    }
                    let guest = writers.endpoint(moot, facts.authenticated_initiator?).ok()?;
                    insigne::delegation::PlaceLink::listed(moot, guest)
                });
                let outcome = admit_place_stream(
                    stream,
                    &facts,
                    &policy,
                    &ledger_snapshot,
                    now_ms,
                    live_sessions,
                    link,
                )
                .await;
                match outcome {
                    Ok(Ok(admitted)) => {
                        let [grant, leaf] = admitted.claims.delegations.as_slice() else {
                            task_refused.fetch_add(1, Ordering::SeqCst);
                            continue;
                        };
                        let proof = VisitProof::new(
                            directory.clone(), moot, &grant.certificate, &leaf.certificate,
                        );
                        match host.serve_admitted_checked(
                            admitted, move || clock.now_ms(), move || proof.current(serving, Some(holder)),
                        ) {
                            Ok(served) => {
                                task_admitted.fetch_add(1, Ordering::SeqCst);
                                task_live.fetch_add(1, Ordering::SeqCst);
                                let slot = Arc::clone(&task_live);
                                tokio::spawn(async move {
                                    if let Err(error) = served.finished().await {
                                        tracing::warn!(
                                            %error,
                                            "a served projection did not finish"
                                        );
                                    }
                                    slot.fetch_sub(1, Ordering::SeqCst);
                                });
                            },
                            Err(error) => {
                                task_refused.fetch_add(1, Ordering::SeqCst);
                                tracing::debug!(%error, "place projection declined");
                            },
                        }
                    },
                    Ok(Err(refusal)) => {
                        task_refused.fetch_add(1, Ordering::SeqCst);
                        tracing::info!(?refusal, "projection session refused at the door");
                    },
                    Err(graphshell_host::carrier::ProjectionAcceptError::Handshake(error)) => {
                        task_refused.fetch_add(1, Ordering::SeqCst);
                        tracing::info!(%error, "projection handshake did not complete");
                    },
                    Err(error) => {
                        tracing::debug!(%error, "place projection accept loop ended");
                        break;
                    },
                }
            }
        });

        Ok(Self {
            live,
            refused,
            admitted,
            revocations,
            accept: Some(accept),
        })
    }

    pub(crate) fn withdraw(&self, statement: &SignedDelegationRevocation) -> Result<(), String> {
        fold_revocation(&self.revocations, statement)
    }

    pub(crate) fn watch_counters(&self) -> ProjectionWatchCounters {
        ProjectionWatchCounters {
            live: Arc::clone(&self.live),
            refused: Arc::clone(&self.refused),
            admitted: Arc::clone(&self.admitted),
        }
    }

    pub(crate) fn snapshot(&self) -> PlaceProjectionSnapshot {
        PlaceProjectionSnapshot {
            live_sessions: self.live.load(Ordering::SeqCst),
            refused: self.refused.load(Ordering::SeqCst),
            route: PROJECTION_ROUTE.to_string(),
        }
    }

    pub(crate) fn abort(&mut self) -> Option<tokio::task::JoinHandle<()>> {
        let accept = self.accept.take();
        if let Some(handle) = &accept {
            handle.abort();
        }
        accept
    }
}

fn fold_revocation(
    ledger: &std::sync::RwLock<RevocationLedger>,
    statement: &SignedDelegationRevocation,
) -> Result<(), String> {
    let mut ledger = ledger
        .write()
        .map_err(|_| "the projection revocation ledger is poisoned".to_string())?;
    let checked = statement
        .check()
        .map_err(|_| "a projection grant revocation does not verify".to_string())?;
    ledger.fold(checked);
    Ok(())
}

pub(crate) struct ProjectionWatchCounters {
    live: Arc<AtomicU32>,
    refused: Arc<AtomicU64>,
    admitted: Arc<AtomicU64>,
}

impl ProjectionWatchCounters {
    pub(crate) fn total(&self) -> u64 {
        u64::from(self.live.load(Ordering::SeqCst))
            + self.refused.load(Ordering::SeqCst)
            + self.admitted.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use identity::{IdentityProvider, InMemoryProvider, delegation::Issue};

    #[test]
    fn projection_revocation_checks_before_folding_and_keeps_the_issuer_boundary() {
        let issuer = InMemoryProvider::from_seed([0xa7; 32]);
        let stranger = InMemoryProvider::from_seed([0xa8; 32]);
        let moot = [0x51; 32];
        let subject = [0x61; 32];
        let grant = issue_projection_grant(&issuer, moot, subject, 50, Some(900)).unwrap();
        let revocation =
            projection_grant_revocation(&issuer, moot, subject, 50, Some(900), 60).unwrap();
        let ledger = std::sync::RwLock::new(RevocationLedger::new());

        let mut tampered = revocation.clone();
        tampered.revocation.at_ms += 1;
        assert_eq!(
            fold_revocation(&ledger, &tampered).unwrap_err(),
            "a projection grant revocation does not verify"
        );
        assert!(ledger.read().unwrap().is_empty());

        let other_issuer = SignedDelegationRevocation::issue(
            &stranger,
            DelegationRevocation::new(
                grant.certificate.id(),
                stranger.master_public_key().to_bytes(),
                grant.certificate.scope.clone(),
                60,
                [0x71; 32],
            ),
        )
        .unwrap();
        fold_revocation(&ledger, &other_issuer).unwrap();
        assert!(!ledger.read().unwrap().revokes(&grant.certificate));

        fold_revocation(&ledger, &revocation).unwrap();
        assert!(ledger.read().unwrap().revokes(&grant.certificate));
    }
}
