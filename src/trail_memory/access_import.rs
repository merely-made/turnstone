// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The bridge between `BrowsingTrace/v1` and access history (synthesis D37).
//!
//! One direction is the import: every stored trace event becomes one
//! [`AccessRecord`] whose id is derived from the event's place in its stored
//! segment, so converting the same segment twice yields the same records and a
//! repeated or resumed import adds nothing. The other direction is a read
//! shape only: Eidetic's recall mint takes traversal events, so access history
//! is laid out as events for it. Nothing here writes a trace.
//!
//! A native trace event carries an address, the address it came from, a
//! transition and a time. Its title is always absent (titles are overlaid at
//! mint), its dwell is absent and its candidate list is empty, so an access
//! record holds all of it.

use std::collections::BTreeMap;

use eidetic::{BrowsingTrace, PageRef, PrivacyClass, TraceEvent, TraceTransition};
use pandect::access::{AccessAction, AccessRecord, AccessTransition};
use uuid::Uuid;

/// `capture_source` of a record converted from a stored trace event.
pub(super) const IMPORT_CAPTURE_SOURCE: &str = "turnstone.browsing-trace-import/v1";

/// What the import knows that a trace event does not say.
pub(super) struct ImportContext<'a> {
    pub device: &'a str,
    pub application: &'a str,
    pub handler: &'a str,
    pub privacy: PrivacyClass,
}

pub(super) fn access_transition(transition: TraceTransition) -> AccessTransition {
    match transition {
        TraceTransition::LinkClick => AccessTransition::LinkClick,
        TraceTransition::UrlTyped => AccessTransition::UrlTyped,
        TraceTransition::Back => AccessTransition::Back,
        TraceTransition::Forward => AccessTransition::Forward,
        TraceTransition::Reload => AccessTransition::Reload,
        TraceTransition::Redirect => AccessTransition::Redirect,
        TraceTransition::TabSpawn => AccessTransition::TabSpawn,
        TraceTransition::Restore => AccessTransition::Restore,
        TraceTransition::Imported => AccessTransition::Imported,
        TraceTransition::Unknown => AccessTransition::Unknown,
    }
}

pub(super) fn trace_transition(transition: AccessTransition) -> TraceTransition {
    match transition {
        AccessTransition::LinkClick => TraceTransition::LinkClick,
        AccessTransition::UrlTyped => TraceTransition::UrlTyped,
        AccessTransition::Back => TraceTransition::Back,
        AccessTransition::Forward => TraceTransition::Forward,
        AccessTransition::Reload => TraceTransition::Reload,
        AccessTransition::Redirect => TraceTransition::Redirect,
        AccessTransition::TabSpawn => TraceTransition::TabSpawn,
        AccessTransition::Restore => TraceTransition::Restore,
        AccessTransition::Imported => TraceTransition::Imported,
        AccessTransition::Unknown => TraceTransition::Unknown,
    }
}

/// An event's place in its stored segment, kept on the record as
/// `source_event_id` so events sharing a millisecond read back in the order
/// they were stored.
fn sequence(started_at_ms: u64, index: usize) -> String {
    format!("{started_at_ms}:{index}")
}

/// The record id of the `index`th event of a stored segment. A stored segment
/// is never rewritten, so its owner, bounds and an event's index name that
/// event for good.
pub(super) fn import_record_id(trace: &BrowsingTrace, index: usize, event: &TraceEvent) -> Uuid {
    let mut hasher = blake3::Hasher::new();
    for part in [
        IMPORT_CAPTURE_SOURCE,
        trace.owner.as_str(),
        event.to.url.as_str(),
    ] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    for number in [
        trace.started_at_ms,
        trace.ended_at_ms,
        index as u64,
        event.at_ms,
    ] {
        hasher.update(&number.to_le_bytes());
    }
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

/// One stored segment as access records. `container` names the graph node an
/// address belongs to; which node that is for an address the graph no longer
/// holds is the caller's to settle.
pub(super) fn imported_records(
    trace: &BrowsingTrace,
    context: &ImportContext<'_>,
    container: &dyn Fn(&str) -> Uuid,
) -> Vec<AccessRecord> {
    trace
        .events
        .iter()
        .enumerate()
        .map(|(index, event)| AccessRecord {
            record_id: import_record_id(trace, index, event),
            container_id: container(&event.to.url),
            address: event.to.url.clone(),
            action: AccessAction::Open,
            persona: trace.owner.clone(),
            device: context.device.to_owned(),
            application: context.application.to_owned(),
            at_ms: event.at_ms,
            handler: context.handler.to_owned(),
            dwell_ms: event.dwell_ms,
            referring_container_id: event.from.as_ref().map(|from| container(&from.url)),
            referring_address: event.from.as_ref().map(|from| from.url.clone()),
            transition: access_transition(event.transition),
            capture_source: IMPORT_CAPTURE_SOURCE.to_owned(),
            source_event_id: Some(sequence(trace.started_at_ms, index)),
            privacy: context.privacy,
        })
        .collect()
}

fn order_key(record: &AccessRecord) -> (u64, (u64, u64), Uuid) {
    let stored = record
        .source_event_id
        .as_deref()
        .and_then(|id| {
            let (segment, index) = id.split_once(':')?;
            Some((segment.parse().ok()?, index.parse().ok()?))
        })
        .unwrap_or((u64::MAX, u64::MAX));
    (record.at_ms, stored, record.record_id)
}

fn event_from_record(record: &AccessRecord) -> TraceEvent {
    TraceEvent {
        from: record.referring_address.as_ref().map(|url| PageRef {
            url: url.clone(),
            title: None,
        }),
        to: PageRef {
            url: record.address.clone(),
            title: None,
        },
        transition: trace_transition(record.transition),
        at_ms: record.at_ms,
        dwell_ms: record.dwell_ms,
        candidates: Vec::new(),
    }
}

/// Access history as the traversal corpus recall mints from: one trace per
/// persona, opens only, oldest first.
pub(super) fn traces_from_records(records: &[AccessRecord]) -> Vec<BrowsingTrace> {
    let mut by_owner: BTreeMap<&str, Vec<&AccessRecord>> = BTreeMap::new();
    for record in records {
        if record.action == AccessAction::Open {
            by_owner
                .entry(record.persona.as_str())
                .or_default()
                .push(record);
        }
    }
    by_owner
        .into_iter()
        .map(|(owner, mut records)| {
            records.sort_by_key(|record| order_key(record));
            BrowsingTrace::from_events(owner, records.into_iter().map(event_from_record).collect())
        })
        .collect()
}

#[cfg(test)]
#[path = "access_import_tests.rs"]
mod tests;
