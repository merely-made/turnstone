use std::path::Path;

use app_host::{ActionSink, AppScript, Budget, Refusal, watchdog};
use servitor::Subject;
use servitor::delegation::DelegationTable;

use crate::action::Action;
use crate::ring::{self, EnvelopeError};

pub struct RingSink {
    authority: DelegationTable,
    subject: Subject,
    pub accepted: Vec<Action>,
    pub refusals: Vec<String>,
}

impl RingSink {
    pub fn new(authority: DelegationTable, subject: Subject) -> Self {
        Self {
            authority,
            subject,
            accepted: Vec::new(),
            refusals: Vec::new(),
        }
    }
}

impl ActionSink for RingSink {
    fn emit(&mut self, name: &str, payload: &str) -> Result<(), Refusal> {
        let action = match ring::decode_envelope(name, payload) {
            Ok(action) => action,
            Err(EnvelopeError::Unknown(name)) => {
                let refusal = Refusal::Unknown(name);
                self.refusals.push(format!("{refusal:?}"));
                return Err(refusal);
            },
            Err(EnvelopeError::Malformed(why)) => {
                let refusal = Refusal::Malformed(why);
                self.refusals.push(format!("{refusal:?}"));
                return Err(refusal);
            },
        };
        if let Err(why) = ring::emit_allowed(&self.authority, self.subject, &action) {
            self.refusals.push(why.clone());
            return Err(Refusal::Denied(why));
        }
        self.accepted.push(action);
        Ok(())
    }
}

pub struct ComponentRun {
    pub actions: Vec<Action>,
    pub refusals: Vec<String>,
    pub logs: Vec<String>,
}

pub fn run(
    path: &Path,
    authority: &DelegationTable,
    subject: Subject,
    kind: &str,
    payload: &str,
) -> Result<ComponentRun, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("component bytes: {err}"))?;
    run_bytes(&bytes, authority, subject, kind, payload)
}

pub fn run_bytes(
    bytes: &[u8],
    authority: &DelegationTable,
    subject: Subject,
    kind: &str,
    payload: &str,
) -> Result<ComponentRun, String> {
    let engine = app_host::guarded_engine().map_err(|err| format!("engine: {err}"))?;
    let _watchdog = watchdog(&engine);
    let granted = ring::granted_ring_names(authority, subject);
    let mut script = AppScript::attach_blocking_bytes(
        &engine,
        bytes,
        RingSink::new(authority.clone(), subject),
        granted,
        Budget::interactive(),
    )
    .map_err(|err| format!("instantiate: {err}"))?;
    script
        .activate_blocking()
        .map_err(|err| format!("activate: {err}"))?;
    script
        .on_event_blocking(kind, payload)
        .map_err(|err| format!("turn: {err}"))?;
    if let Err(err) = script.deactivate_blocking() {
        tracing::warn!(%err, "component deactivate failed");
    }
    let logs = script.logs().to_vec();
    let sink = script.sink();
    Ok(ComponentRun {
        actions: sink.accepted.clone(),
        refusals: sink.refusals.clone(),
        logs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use identity::IdentityProvider;
    use servitor::Mode;

    fn subject() -> Subject {
        Subject::new([3u8; 32])
    }

    #[test]
    fn the_sink_queues_granted_emissions_and_refuses_the_rest() {
        let user = crate::identity::RootIdentity::from_seed([8u8; 32]);
        let mut authority = DelegationTable::new(user.master_public_key().to_bytes());
        let caps = vec![(crate::ring::Ring::Navigate.cap().unwrap(), Mode::Write)];
        for cert in crate::denizen::issue_install_certificates(&user, subject(), &caps, 1_000) {
            let resource = crate::denizen::residency_resource(&subject().to_hex());
            authority.adopt(cert, &resource).unwrap();
        }
        authority.set_now(2_000);
        let mut sink = RingSink::new(authority, subject());

        assert!(
            sink.emit("open-address", r#"{"url": "https://a.test"}"#)
                .is_ok()
        );
        assert!(matches!(
            sink.emit("close-session", ""),
            Err(Refusal::Denied(why)) if why.contains("session")
        ));
        assert!(matches!(
            sink.emit("confirm-install-denizen", ""),
            Err(Refusal::Denied(why)) if why.contains("host-only")
        ));
        assert!(matches!(
            sink.emit("summon-the-kraken", ""),
            Err(Refusal::Unknown(_))
        ));

        assert_eq!(sink.accepted.len(), 1, "only the granted ring queued");
        assert!(matches!(sink.accepted[0], Action::OpenAddress(_)));
        assert_eq!(sink.refusals.len(), 3);
    }
}
