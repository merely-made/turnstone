use personae::delegation::Issue;
use std::sync::{Arc, RwLock};

use graphshell_endpoint::ResumableProjectionSource;
use graphshell_host::carrier::{accept_projection_session, projection_alpn, projection_policy};
use graphshell_host::lifecycle::SessionAuthority;
use graphshell_host::resume::ResumeFixtureEndpoint;
use graphshell_host::session_loop::serve_admitted_session;
use insigne::delegation::{DelegationRevocation, SignedDelegationRevocation};
use murm_sync::IrohOverlay;
use murm_sync::overlay::MdnsDiscoveryMode;
use notochord::{NetworkId, RevocationLedger, TrustedRoot};
use personae::{IdentityProvider, InMemoryProvider};
use transport::IrohTransport;

use crate::ROOT_AUTHORITY;
use crate::identity::{assert_same_key, hex8, now_ms, profile};

pub(crate) async fn serve(
    owner: InMemoryProvider,
    me: InMemoryProvider,
    seed: [u8; 32],
    network: NetworkId,
    revoked: bool,
) -> Result<(), String> {
    let carrier = IrohOverlay::builder()
        .mdns(MdnsDiscoveryMode::Active)
        .mount(Arc::new(
            IrohTransport::builder_from_seed_ref(&seed)
                .alpns(vec![projection_alpn()])
                .bind()
                .await
                .map_err(|e| format!("bind: {e}"))?,
        ))
        .await
        .map_err(|e| format!("mount: {e}"))?;
    assert_same_key(&carrier, &me)?;

    let ticket = carrier.ticket().await.map_err(|e| format!("ticket: {e}"))?;
    println!("g5_peer serve");
    println!("  ticket: {ticket}");
    println!("  run on the other device:");
    println!("    g5_peer connect --peer {ticket}");
    if revoked {
        println!("  the grant will be revoked after session 2");
    }
    println!("  waiting for a peer...");

    let policy = projection_policy(
        network,
        vec![TrustedRoot {
            authority: ROOT_AUTHORITY,
            issuer: owner.master_public_key().to_bytes(),
        }],
        vec![profile()],
        None,
    );
    let revocations = RwLock::new(RevocationLedger::new());

    let mut endpoint = ResumeFixtureEndpoint::new();

    for attempt in 1.. {
        println!("  waiting for session {attempt}...");
        let admission_ledger = revocations.read().expect("ledger lock").clone();
        let outcome = accept_projection_session(&carrier, &policy, &admission_ledger, now_ms(), 0)
            .await
            .map_err(|e| format!("accept: {e}"))?;
        let mut session = match outcome {
            Ok(session) => session,
            Err(refusal) => {
                println!("  refused: {refusal:?}");
                return Ok(());
            },
        };
        println!(
            "  session {attempt}: admitted subject {} for {}",
            hex8(&session.principal.subject),
            session.principal.action.action
        );

        let authority = SessionAuthority::retain_admitted(&session);

        if revoked
            && attempt == 3
            && let Some(certificate) = session.claims.delegations.first()
        {
            let statement = SignedDelegationRevocation::issue(
                &owner,
                DelegationRevocation::new(
                    certificate.certificate.id(),
                    owner.master_public_key().to_bytes(),
                    certificate.certificate.scope.clone(),
                    now_ms(),
                    [12; 32],
                ),
            )
            .expect("issue revocation");
            let checked = statement
                .check()
                .expect("the owner's own revocation checks");
            revocations.write().expect("ledger lock").fold(checked);
            println!("  grant revoked");
        }

        let mut resume = |endpoint: &mut ResumeFixtureEndpoint, request| {
            ResumableProjectionSource::resume(endpoint, request).map_err(|error| error.to_string())
        };
        let summary = serve_admitted_session(
            &mut session,
            &authority,
            &revocations,
            &mut endpoint,
            &mut resume,
            now_ms,
        )
        .await
        .map_err(|e| format!("serve: {e}"))?;

        println!(
            "  session {attempt}: served {} request(s); ended {:?}",
            summary.answered, summary.end
        );
        if matches!(
            summary.end,
            graphshell_host::session_loop::SessionEnd::Lapsed(_)
        ) {
            println!("  authority lapsed; not accepting further sessions");
            return Ok(());
        }
    }
    Ok(())
}
