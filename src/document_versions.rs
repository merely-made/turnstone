// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Turnstone's personal file tile. One serialized writer per profile. The
//! long-lived bridge follows custody changes; individual tickets do not.
use crate::custody_binding::BoundSealer;
use crate::identity::RootIdentity;
use eidetic::{Hash, PrivacyClass, Store, custody::CustodyScope};
use graphshell_host::document_checkpoint::{Revision, Showing};
use knot_document::{
    DocumentCheckpointHooks, KnotDocumentCheckpointBaselineV1 as Base,
    KnotDocumentCheckpointSourceV1 as Snapshot,
};
use mere::{
    checkpoint::{Scope, Selection, Syntax},
    dataset::IndexedDataset,
};
use muniment::DirectoryBackend;
use pandect::document::{
    Baseline, Binding, Source, Trigger, Triggers,
    owner::{Admission, Owner, Request, Retained, State},
    profile::schema,
};
use pollster::block_on;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use uuid::Uuid;
#[cfg(feature = "authoring")]
mod citations;
mod comparison;
mod disclosure;
mod draft;
mod effects;
#[cfg(feature = "peers")]
pub(crate) mod group_route;
mod journal;
#[cfg(feature = "authoring")]
pub(crate) mod paired;
#[cfg(test)]
pub(crate) mod recovery_tests;
use journal::Keys;

const LOCKED: &str = "Personal custody is locked";
const PARTIAL: &str = "Saved, version not kept";

#[derive(Default)]
struct Inner {
    keys: Option<Keys>,
    graph: Option<Projection>,
    pending: BTreeMap<Uuid, (PathBuf, Trigger)>,
    reservation_errors: BTreeMap<Uuid, String>,
    last_capture: BTreeMap<PathBuf, std::time::Instant>,
    latest: BTreeMap<PathBuf, Uuid>,
    status: BTreeMap<PathBuf, String>,
    triggers: Triggers,
    accepted_facets: BTreeSet<Uuid>,
    reproject: bool,
    #[cfg(feature = "peers")]
    route: group_route::Route,
}

struct Projection {
    session: Uuid,
    revision: String,
    index: IndexedDataset,
    profiles: BTreeMap<Uuid, serde_json::Value>,
    inherited: BTreeMap<Uuid, Option<serde_json::Value>>,
    showings: BTreeMap<String, Vec<(Uuid, Option<String>)>>,
}

#[derive(Clone, Default)]
pub(crate) struct Bridge(
    Arc<Mutex<Inner>>,
    #[cfg(feature = "authoring")] Arc<Mutex<Option<PathBuf>>>,
);
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
impl Bridge {
    pub(crate) fn configure(&self, triggers: Triggers) {
        if let Ok(mut state) = self.0.lock() {
            state.triggers = triggers;
        }
    }
    #[cfg(feature = "authoring")]
    pub(crate) fn set_evidence_root(&self, path: Option<PathBuf>) {
        if let Ok(mut root) = self.1.lock() {
            *root = path
        }
    }
    pub(crate) fn lock(&self) {
        if let Ok(mut inner) = self.0.lock() {
            *inner = Inner {
                triggers: inner.triggers.clone(),
                ..Default::default()
            };
        }
    }
    pub(crate) fn unlock(
        &self,
        data: &Path,
        root: Arc<RootIdentity>,
        bound: Arc<BoundSealer>,
        principal: [u8; 32],
    ) -> Result<(), String> {
        let keys = Keys::new(data, root, bound, principal)?;
        // Capture the recovery set before publishing this connection. A new
        // guarded write can still be in flight when the worker starts.
        keys.recover_owned()?;
        let outstanding = keys.outstanding()?;
        let mut state = self.0.lock().map_err(err)?;
        *state = Inner {
            triggers: keys.settings.triggers.clone(),
            keys: Some(keys.clone()),
            ..Default::default()
        };
        drop(state);
        self.schedule(keys, None, outstanding);
        Ok(())
    }

    /// Maintain the held index on graph publication, never scan a mutable
    /// graph on the native Save path. The revision is an owner frontier,
    /// not a claim about a Pandect journal prefix.
    pub(crate) fn project(&self, session: Uuid, graph: &kernel::graph::Graph) {
        let Ok(mut state) = self.0.lock() else { return };
        if state.keys.is_none() {
            return;
        }
        // The note profile is a producer-owned native facet, distinct from
        // the graph's assertions, attention state and research-note choice.
        // A facet-only edit need not change the RDF projection key.
        let note = periplus::FacetId::new(crate::content_classes::NOTE_DOCUMENT_FACET);
        let profiles: BTreeMap<_, _> = graph
            .facets()
            .iter()
            .filter_map(|(node, _)| {
                graph
                    .facets()
                    .get(node, &note)
                    .map(|value| (*node, value.clone()))
            })
            .collect();
        if state.graph.as_ref().is_some_and(|g| {
            g.session == session && g.index.is_current(graph) && g.profiles == profiles
        }) {
            return;
        }
        use mere::RdfSource;
        let mut showings = BTreeMap::<_, Vec<_>>::new();
        for (key, node) in graph.nodes() {
            let resource = graph
                .shown_resource_id(key)
                .and_then(|id| graph.resource_graph().resource(id))
                .map(|r| r.canonical_iri().to_owned());
            showings
                .entry(node.primary_address().as_url_str().to_owned())
                .or_default()
                .push((node.id, resource));
        }
        state.reproject = true;
        let inherited = state
            .graph
            .take()
            .map(|old| old.inherited)
            .unwrap_or_default();
        state.graph = Some(Projection {
            profiles,
            inherited,
            showings,
            session,
            revision: format!("{session}/{}", Uuid::new_v4()),
            index: IndexedDataset::for_graph(graph),
        });
    }

    fn schedule(&self, keys: Keys, request: Option<(Uuid, PathBuf)>, outstanding: Vec<Uuid>) {
        let bridge = self.clone();
        let on_failure = request.clone();
        let result = std::thread::Builder::new()
            .name("document-retention".into())
            .spawn(move || {
                let jobs = if let Some(job) = request {
                    vec![job]
                } else {
                    match keys.recover(outstanding) {
                        Ok(jobs) => jobs,
                        Err(e) => {
                            tracing::warn!(%e,"could not resume document history");
                            return;
                        },
                    }
                };
                for (id, path) in jobs {
                    let outcome = keys.complete(id);
                    if let Ok(mut state) = bridge.0.lock()
                        && state.keys.as_ref().is_some_and(|k| k.same_session(&keys))
                        && let Some((requested, trigger)) = state.pending.remove(&id)
                        && requested == path
                    {
                        if state.latest.get(&path) != Some(&id) {
                            continue;
                        }
                        let label = match outcome {
                            Ok(_) => "Version kept".to_string(),
                            Err(e) if trigger == Trigger::Save => format!(
                                "{PARTIAL}: {e}. Unlock again to retry the retained capture."
                            ),
                            Err(e) => format!(
                                "Version not kept: {e}. Unlock again to retry the retained capture."
                            ),
                        };
                        state.status.insert(path, label);
                    }
                }
            });
        if let Err(e) = result
            && let Some((_, path)) = on_failure
            && let Ok(mut state) = self.0.lock()
        {
            state
                .status
                .insert(path, format!("Keeping paused: {e}. Will retry on unlock."));
        }
    }

    fn prepare(
        &self,
        path: &Path,
        source: Snapshot,
        reason: Trigger,
    ) -> Result<(Uuid, Keys), String> {
        let mut state = self.0.lock().map_err(err)?;
        let keys = state.keys.clone().ok_or(LOCKED)?;
        let graph = state.graph.as_ref().ok_or("Document graph unavailable")?;
        let mut journal = keys.journal()?;
        let existing = journal.lookup(path)?;
        let document = existing.unwrap_or_else(Uuid::new_v4);
        let (generation, parents) = journal.next(document)?;
        #[cfg(feature = "authoring")]
        let address = source.address.clone();
        let mut source = source;
        let effects = std::mem::take(&mut source.effects);
        let (mut capture, expected, result) = graph.observe(&keys, document, generation, source)?;
        effects::attach(&mut capture, &keys.settings.evidence, effects)?;
        #[cfg(feature = "authoring")]
        let capture = {
            let mut capture = capture;
            if let Some(root) = self.1.lock().map_err(err)?.as_deref() {
                citations::attach(root, &address, &mut capture, &keys.settings.evidence)?;
            }
            capture
        };
        let id = Uuid::new_v4();
        let req = Request {
            id,
            author: keys.author(),
            authority: "turnstone.personal".into(),
            claimant: keys.scope(),
            parents,
            at_ms: now(),
            trigger: reason,
            label: String::new(),
        };
        let write = (reason == Trigger::Save).then_some((expected, result));
        journal.prepare(path, req, &capture, write)?;
        if reason == Trigger::Save
            && keys.settings.quota_bytes.is_some()
            && let Err(message) = journal.reserve_save(document, id)
        {
            state.reservation_errors.insert(id, message);
        }
        // Keep every in-flight ticket until its own acknowledgement.
        state.pending.insert(id, (path.to_owned(), reason));
        state
            .last_capture
            .insert(path.to_owned(), std::time::Instant::now());
        state.latest.insert(path.to_owned(), id);
        state.status.remove(path);
        drop(journal);
        Ok((id, keys))
    }
}

impl Projection {
    fn observe(
        &self,
        keys: &Keys,
        document: Uuid,
        generation: u64,
        source: Snapshot,
    ) -> Result<(pandect::document::Capture, Option<Hash>, Hash), String> {
        let graph = self;
        let address = source.address.clone();
        let (showing, resource)=match graph.showings.get(&address).map(Vec::as_slice){
            None|Some([])=>(document,address.clone()),
            Some([(node,resource)])=>(*node,resource.clone().unwrap_or_else(||address.clone())),
            _=>return Err("Several showings share this address. Select the document showing before keeping context.".into()),
        };
        let mut owned_facets = BTreeMap::new();
        // Undo of the first published override reaches the inherited
        // value from before Save, even after the live graph has caught up.
        let profile = if source.draft_facets_dirty && source.draft_facets.is_none() {
            graph
                .inherited
                .get(&document)
                .map_or_else(|| graph.profiles.get(&showing), Option::as_ref)
        } else {
            graph.profiles.get(&showing)
        };
        if let Some(profile) = profile {
            owned_facets.insert(
                crate::content_classes::NOTE_DOCUMENT_FACET.to_string(),
                pandect::document::Part {
                    schema: schema("turnstone.note/v1"),
                    bytes: serde_json::to_vec(profile).map_err(err)?,
                },
            );
        }
        if let Some(bytes) = source.draft_facets.as_deref() {
            owned_facets = draft::decode(bytes, document)?;
        }
        let showing = format!("urn:uuid:{showing}");
        let endpoints = [&address, &resource, &showing]
            .into_iter()
            .map(|name| {
                oxrdf::NamedNode::new(name.clone())
                    .map(Into::into)
                    .map_err(err)
            })
            .collect::<Result<HashSet<_>, _>>()?;
        let selection = Selection {
            endpoints,
            identity_predicates: HashSet::from([
                oxrdf::NamedNode::new_unchecked(mere::SCHEMA_NAME),
                oxrdf::NamedNode::new_unchecked(mere::RDFS_LABEL),
            ]),
        };
        let domain = "turnstone.personal".to_string();
        let scope = Scope {
            domain: domain.clone(),
            revision: graph.revision.clone(),
            selection: address.clone(),
            history: false,
            vocabularies: BTreeSet::new(),
        };
        let context = selection.capture(&graph.index, scope, |_| keys.live())?;
        let format = source.format.media_type();
        let schema = schema(format);
        let result = Hash::of(&source.working);
        let (expected, baseline) = match source.baseline {
            Base::NeverSaved => (None, Baseline::NeverSaved),
            Base::SameAsWorking => (Some(result), Baseline::SameAsWorking),
            Base::Distinct(base) => (
                Some(Hash::of(&base)),
                Baseline::Distinct(Source::single(schema, base)),
            ),
        };
        let binding = Binding {
            document,
            domain,
            generation,
            format: format.into(),
            showing,
            resource,
        };
        let revision = Revision {
            showing: Showing {
                binding: binding.clone(),
                instance: graph.session.to_string(),
            },
            baseline,
            working: Source::single(schema, source.working),
            owned_facets,
            assets: BTreeMap::new(),
        };
        let capture = revision.with_context(context, keys.settings.evidence.revision.clone())?;
        Ok((capture, expected, result))
    }
}

impl DocumentCheckpointHooks for Bridge {
    fn preview_export(&self, id: &str, kind: &str) -> Result<(String, String), String> {
        self.preview_disclosure(id, kind)
    }
    fn export_version(
        &self,
        id: &str,
        destination: &Path,
        kind: &str,
        guard: &str,
    ) -> Result<String, String> {
        self.disclose_to(id, destination, kind, guard)
    }
    fn compare_version(&self, id: &str, path: &Path, source: Snapshot) -> Result<String, String> {
        self.review_version(id, path, source).map(|r| r.0)
    }
    fn review_version(
        &self,
        id: &str,
        path: &Path,
        source: Snapshot,
    ) -> Result<(String, Option<String>), String> {
        self.review(id, path, source)
    }
    fn restore_version(
        &self,
        id: &str,
        path: &Path,
        source: Snapshot,
        guard: &str,
    ) -> Result<(String, Option<Vec<u8>>), String> {
        self.restore(id, path, source, guard)
    }
    fn history_available(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|state| state.keys.as_ref().is_some_and(Keys::live))
    }
    fn history_generation(&self) -> u64 {
        self.0
            .lock()
            .ok()
            .and_then(|state| state.keys.as_ref()?.bound.epoch())
            .unwrap_or(0)
    }
    fn saved_copy(
        &self,
        original: &Path,
        destination: &Path,
        source: Snapshot,
    ) -> Result<String, String> {
        let keys = self.0.lock().map_err(err)?.keys.clone().ok_or(LOCKED)?;
        keys.journal()?.saved_copy(original, destination, source)?;
        Ok("Saved as a new document".into())
    }
    fn periodic_due(&self, path: &Path) -> bool {
        let Ok(state) = self.0.try_lock() else {
            return false;
        };
        state.last_capture.get(path).is_some_and(|instant| {
            state.triggers.due(
                Trigger::Periodic,
                true,
                instant.elapsed().as_millis() as u64,
            ) && state.keys.as_ref().is_some_and(Keys::live)
                && !state.pending.values().any(|(p, _)| p == path)
        })
    }
    fn accepted_edit(&self, path: &Path) -> Result<(), String> {
        let keys = self.0.lock().map_err(err)?.keys.clone().ok_or(LOCKED)?;
        keys.journal()?.bind_edit(path)?;
        self.0
            .lock()
            .map_err(err)?
            .last_capture
            .entry(path.to_owned())
            .or_insert_with(std::time::Instant::now);
        Ok(())
    }
    fn initial_draft_facets(&self, path: &Path) -> Result<Option<Vec<u8>>, String> {
        self.initial_facets(path)
    }
    fn saved_draft_facets(&self, ticket: &str) -> Option<bool> {
        let Some((id, _)) = ticket.split_once('@') else {
            return Some(false);
        };
        Some(
            Uuid::parse_str(id)
                .is_ok_and(|id| self.0.lock().is_ok_and(|s| s.accepted_facets.contains(&id))),
        )
    }
    fn prepare_save(&self, path: &Path, source: Snapshot) -> Result<String, String> {
        self.prepare_both(path, source)
    }
    fn finish_save(&self, ticket: &str, written: bool) -> Result<String, String> {
        self.finish_both(ticket, written)
    }
    fn keep(&self, path: &Path, source: Snapshot, reason: &str) -> Result<String, String> {
        let trigger = match reason {
            "pre-macro" => Trigger::BeforeMacro,
            "pre-destructive" => Trigger::BeforeDestructiveBatch,
            "dirty-close" => Trigger::DirtyClose,
            "periodic" => Trigger::Periodic,
            _ => Trigger::Manual,
        };
        let state = self.0.lock().map_err(err)?;
        let elapsed = state
            .last_capture
            .get(path)
            .map_or(0, |last| last.elapsed().as_millis() as u64);
        if !state.triggers.due(
            trigger,
            source.draft_facets_dirty || !matches!(source.baseline, Base::SameAsWorking),
            elapsed,
        ) {
            return Ok("Automatic capture disabled".into());
        }
        drop(state);
        let (id, keys) = self.prepare(path, source, trigger)?;
        self.schedule(keys, Some((id, path.to_owned())), Vec::new());
        Ok("Keeping version".into())
    }
    fn can_release_versions(&self) -> bool {
        true
    }
    fn release_version(&self, id: &str) -> Result<(), String> {
        let keys = self.0.lock().map_err(err)?.keys.clone().ok_or(LOCKED)?;
        keys.journal()?.release(Uuid::parse_str(id).map_err(err)?)
    }
    fn version_status(&self, path: &Path) -> Option<String> {
        self.0.lock().ok()?.status.get(path).cloned()
    }
    fn versions(&self, path: &Path) -> Result<Vec<(String, String)>, String> {
        let keys = self.0.lock().map_err(err)?.keys.clone().ok_or(LOCKED)?;
        keys.journal()?.versions(path)
    }
    fn open_version(&self, id: &str) -> Result<(Vec<u8>, String), String> {
        let keys = self.0.lock().map_err(err)?.keys.clone().ok_or(LOCKED)?;
        keys.open(Uuid::parse_str(id).map_err(err)?)
    }
}

impl Bridge {
    fn finish_history(&self, ticket: &str, written: bool) -> Result<String, String> {
        if ticket == "disabled" || ticket == "locked" {
            return Ok(if !written {
                "Save failed".into()
            } else if ticket == "locked" {
                format!("{PARTIAL}: {LOCKED}")
            } else {
                "Saved".into()
            });
        }
        let id = Uuid::parse_str(ticket).map_err(err)?;
        let (keys, path) = {
            let state = self.0.lock().map_err(err)?;
            let (Some(keys), Some((path, Trigger::Save))) = (&state.keys, state.pending.get(&id))
            else {
                return Ok(if written {
                    format!("{PARTIAL}: original session unavailable")
                } else {
                    "Save failed".into()
                });
            };
            (keys.clone(), path.clone())
        };
        keys.written(id, written, &path).map_err(|e| {
            if written {
                format!("{PARTIAL}: {e}")
            } else {
                format!("Save failed: {e}")
            }
        })?;
        if !written {
            let mut state = self.0.lock().map_err(err)?;
            state.pending.remove(&id);
            state.reservation_errors.remove(&id);
            return Ok("Save failed".into());
        }
        let mut state = self.0.lock().map_err(err)?;
        if let Some(reason) = state.reservation_errors.remove(&id) {
            state.pending.remove(&id);
            return Ok(format!(
                "{PARTIAL}: {reason}. Free space and unlock again to retry this capture."
            ));
        }
        drop(state);
        self.schedule(keys, Some((id, path.to_owned())), Vec::new());
        Ok("Saved, keeping version".into())
    }
}
