// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The native history writer (synthesis D37, D39). A navigation becomes one
//! [`AccessRecord`] with the address that was really visited. The shell hands
//! it to the trail actor, which saves it to the session's history store (the
//! authority recall reads), and, when the visit has a node, appends it to that
//! node's `graphshell.access-history/v1` facet (the copy that syncs).

use std::collections::HashMap;

use armillary::ActorHandle;
use eidetic::{PrivacyClass, TraceTransition};
use pandect::access::{AccessAction, AccessRecord};
use uuid::Uuid;

use super::TrailCommand;
use super::access_import::access_transition;

/// `capture_source` of a record the running browser wrote.
pub(crate) const CAPTURE_SOURCE: &str = "turnstone.navigation/v1";
/// `application` and `handler` of every record Turnstone writes.
pub(crate) const APPLICATION: &str = "turnstone";
/// The writing program's provenance label on saved records.
pub(crate) const TOOLING: &str = concat!("turnstone/", env!("CARGO_PKG_VERSION"));
/// What a record's privacy class is: access history syncs to the person's own
/// devices (D37, D40), which is the trusted-peers lane, not local-only.
pub(crate) const PRIVACY: PrivacyClass = PrivacyClass::TrustedPeersOnly;

/// The container a visit with no node of its own hangs on: an id derived from
/// the address, so the same address always names the same container.
pub(crate) fn address_container(address: &str) -> Uuid {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&blake3::hash(address.as_bytes()).as_bytes()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

/// One navigation as the shell saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Visit {
    /// The node the visit happened in, when the graph has one for it.
    pub node: Option<Uuid>,
    pub url: String,
    pub transition: TraceTransition,
    pub at_ms: u64,
}

impl Visit {
    /// The visit a drained event stands for, if it is a navigation. The node
    /// is the one the event names; events that carry only an address take the
    /// node an open graph holds at that address.
    pub(crate) fn of_event(
        app: &crate::app::App,
        event: &crate::observe::AppEvent,
        at_ms: u64,
    ) -> Option<Self> {
        let (url, transition) = super::navigation(event)?;
        let node = match event {
            crate::observe::AppEvent::ContentNavigated { node, .. } => Some(*node),
            _ => app.graph_runtimes.iter().find_map(|runtime| {
                runtime
                    .canvas
                    .graph()
                    .get_node_by_url(&url)
                    .map(|(_, node)| node.id)
            }),
        };
        Some(Self {
            node,
            url,
            transition,
            at_ms,
        })
    }
}

/// Each persona's last visit: the next one's referrer.
type Chain = HashMap<String, (Uuid, String)>;

/// The record for one visit by `persona`, chained to that persona's previous
/// visit in `last`.
fn chain_record(last: &mut Chain, persona: &str, device: &str, visit: &Visit) -> AccessRecord {
    let container = visit
        .node
        .unwrap_or_else(|| address_container(&visit.url));
    let referrer = last.insert(persona.to_owned(), (container, visit.url.clone()));
    AccessRecord {
        record_id: Uuid::new_v4(),
        container_id: container,
        address: visit.url.clone(),
        action: AccessAction::Open,
        persona: persona.to_owned(),
        device: device.to_owned(),
        application: APPLICATION.to_owned(),
        at_ms: visit.at_ms,
        handler: APPLICATION.to_owned(),
        dwell_ms: None,
        referring_container_id: referrer.as_ref().map(|(id, _)| *id),
        referring_address: referrer.map(|(_, address)| address),
        transition: access_transition(visit.transition),
        capture_source: CAPTURE_SOURCE.to_owned(),
        source_event_id: None,
        privacy: PRIVACY,
    }
}

/// The shell's side of the writer: visits held while the persona is not yet
/// known, and each persona's last visit, which becomes the next one's referrer.
#[derive(Default)]
pub(crate) struct TrailFeed {
    /// Visits held while locked, each with the session it happened in (D51).
    pending: Vec<(crate::panes::SessionId, Visit)>,
    last: Chain,
    /// The id visits carry now (synthesis D43); see [`super::device_id`].
    device: Option<String>,
}

impl TrailFeed {
    /// Hold a visit of `session` until the persona is known; false once `cap`
    /// are held (one cap across sessions).
    pub(crate) fn hold(
        &mut self,
        session: crate::panes::SessionId,
        visit: Visit,
        cap: usize,
    ) -> bool {
        if self.pending.len() >= cap {
            return false;
        }
        self.pending.push((session, visit));
        true
    }

    /// File every held visit where it happened (D51), once the persona is
    /// known. The open session's go through [`Self::submit`]. Another
    /// session's are chained among themselves (never to a visit of another
    /// session) and written to that session's history store by the actor; its
    /// node facets are not updated. A session that no longer exists loses its
    /// held visits, with a warning.
    pub(crate) fn file_pending(
        &mut self,
        app: &mut crate::app::App,
        trail: &ActorHandle<TrailCommand>,
        persona: &str,
    ) {
        let open = app.session_id;
        let device = self.device(&app.data_root);
        // Per other session, in order of first appearance: its chain and records.
        type Elsewhere = (crate::panes::SessionId, Chain, Vec<AccessRecord>);
        let mut elsewhere: Vec<Elsewhere> = Vec::new();
        for (session, visit) in std::mem::take(&mut self.pending) {
            if session == open {
                self.submit(app, trail, persona, &visit);
                continue;
            }
            let at = match elsewhere.iter().position(|(id, ..)| *id == session) {
                Some(at) => at,
                None => {
                    elsewhere.push((session, Chain::new(), Vec::new()));
                    elsewhere.len() - 1
                },
            };
            let (_, chain, records) = &mut elsewhere[at];
            records.push(chain_record(chain, persona, &device, &visit));
        }
        for (session, _, records) in elsewhere {
            match super::held_visits::session_memory_dir(&app.data_root, session) {
                Some(directory) => {
                    trail.command(TrailCommand::FileAccessRecords { directory, records });
                },
                None => tracing::warn!(
                    session = %session.as_uuid(),
                    dropped = records.len(),
                    "held visits dropped: their session no longer exists"
                ),
            }
        }
    }

    /// The id visits carry: the one resolved so far, else the profile's saved
    /// id, else the placeholder (which is looked at again next time).
    fn device(&mut self, root: &std::path::Path) -> String {
        if self.device.is_none() {
            self.device = super::device_id::saved(root);
        }
        self.device
            .clone()
            .unwrap_or_else(|| super::device_id::PLACEHOLDER.to_owned())
    }

    /// Custody became unlocked (or the feed is first built): ask the roster
    /// and keep what it answers, so the next visit carries the real id.
    pub(crate) fn refresh_device(
        &mut self,
        root: &std::path::Path,
        source: &dyn super::device_id::RosterDevice,
    ) {
        let id = super::device_id::resolve(root, source);
        self.device = (id != super::device_id::PLACEHOLDER).then_some(id);
    }

    /// Forget every referrer (a session switch starts a fresh chain).
    pub(crate) fn clear_chain(&mut self) {
        self.last.clear();
    }

    /// A session has opened (at start, or after a switch): its referrer chain
    /// starts fresh, and the visits its graph's facets hold that the history
    /// store lacks are copied in. The other way (D67) is asked for here and
    /// done when the store answers: the actor emits what the store holds as
    /// [`crate::action::Update::StoredVisits`], and the app appends to each
    /// node's facet the visits it lacks, so a visit held while locked and
    /// filed to this session's store while it was closed reaches its node,
    /// which is what syncs it. Nothing waits on the store here.
    pub(crate) fn open_session(
        &mut self,
        app: &crate::app::App,
        trail: &ActorHandle<TrailCommand>,
    ) {
        self.clear_chain();
        let records = super::access_facet::facet_records(app);
        if !records.is_empty() {
            trail.command(TrailCommand::AdoptAccessRecords(records));
        }
        trail.command(TrailCommand::ReadAccessRecords);
    }

    /// The record for one visit by `persona`, chained to that persona's
    /// previous visit.
    pub(crate) fn record(&mut self, persona: &str, device: &str, visit: &Visit) -> AccessRecord {
        chain_record(&mut self.last, persona, device, visit)
    }

    /// Write one visit: append it to its node's facet when it has a node, and
    /// send it to the actor, which saves it to the history store.
    pub(crate) fn submit(
        &mut self,
        app: &mut crate::app::App,
        trail: &ActorHandle<TrailCommand>,
        persona: &str,
        visit: &Visit,
    ) {
        let device = self.device(&app.data_root);
        let record = self.record(persona, &device, visit);
        if let Some(node) = visit.node
            && let Err(error) = super::access_facet::append(app, node, &record)
        {
            tracing::warn!(%error, "access history: node facet not updated");
        }
        trail.command(TrailCommand::Record {
            record: Box::new(record),
        });
    }
}
