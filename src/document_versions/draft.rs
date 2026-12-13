// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A review is bound to the retained event, current showing and custody
//! incarnation. A restore changes editor state only. No history is rewound.
use super::*;
use crate::content_classes::{BuiltinContentClasses, NOTE_DOCUMENT_FACET};
use pandect::document::{
    Capture, Part,
    restore::{Guard, Restore, RestoreGate},
};
use periplus::FacetValidator;

type Facets = BTreeMap<String, Part>;
type Draft = (String, Option<Vec<u8>>);
const STALE: &str = "The document changed. Compare with live again.";

pub(super) fn profile(facets: &Facets) -> Result<Option<serde_json::Value>, String> {
    if facets.is_empty() {
        return Ok(None);
    }
    let part = facets
        .get(NOTE_DOCUMENT_FACET)
        .filter(|part| facets.len() == 1 && part.schema == schema("turnstone.note/v1"))
        .ok_or("Unknown document facet or version")?;
    let value: serde_json::Value = serde_json::from_slice(&part.bytes).map_err(err)?;
    BuiltinContentClasses::new()
        .validator
        .validate(&periplus::FacetId::new(NOTE_DOCUMENT_FACET), &value)
        .map_err(err)?;
    if value["version"] != 1 {
        return Err("Unsupported note profile".into());
    }
    Ok(Some(value))
}

// None means inherit the live profile. An encoded empty map is an explicit
// deletion. The document id prevents transplanting a draft to another owner.
pub(super) fn decode(bytes: &[u8], document: Uuid) -> Result<Facets, String> {
    let (version, owner, facets): (u8, Uuid, Facets) =
        serde_json::from_slice(bytes).map_err(err)?;
    if version != 1 || owner != document {
        return Err("Draft facets belong to a different document".into());
    }
    profile(&facets)?;
    Ok(facets)
}

pub(super) fn supported(kept: &Capture, live: &Capture) -> Result<(), String> {
    if kept.binding.format != live.binding.format
        || kept.working.parts.len() != 1
        || kept.working.entry != "source"
        || kept.working.parts["source"].schema != live.working.parts["source"].schema
        || !kept.assets.is_empty()
        || !kept.dependencies.is_empty()
    {
        return Err("The file editor cannot restore this format or its dependencies".into());
    }
    profile(&kept.owned_facets)?;
    std::str::from_utf8(&kept.working.parts["source"].bytes).map_err(err)?;
    Ok(())
}

pub(super) fn ticket(
    keys: &Keys,
    id: &str,
    g: &Guard,
    facets: Option<&[u8]>,
) -> Result<String, String> {
    let bytes = eidetic::pack::to_canonical(&(
        "turnstone.draft-review/v1",
        keys.author(),
        keys.bound.epoch().ok_or(LOCKED)?,
        id,
        g.from,
        &g.binding,
        g.source,
        // Canonical pack excludes null. Zero or one hash preserves absence.
        g.baseline.as_slice(),
        g.owned,
        g.disk.as_slice(),
        &g.graph,
        g.context,
        facets.map(Hash::of).as_slice(),
    ))
    .map_err(err)?;
    Ok(Hash::of(&bytes).to_hex())
}

pub(super) fn disk_digest(path: &Path) -> Result<Option<Hash>, String> {
    match std::fs::File::open(path) {
        Ok(file) => Hash::from_reader(file).map(Some).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}

struct DraftGate<'a> {
    keys: &'a Keys,
    path: &'a Path,
    current: &'a Capture,
    existing: Option<Vec<u8>>,
    result: Option<Draft>,
}

impl RestoreGate for DraftGate<'_> {
    fn commit(&mut self, change: Restore<'_>) -> Result<Hash, String> {
        let disk = disk_digest(self.path)?;
        change.expected.recheck(self.current, disk)?;
        let facets = if *change.owned_facets == self.current.owned_facets {
            self.existing.take()
        } else {
            Some(
                serde_json::to_vec(&(1u8, self.current.binding.document, change.owned_facets))
                    .map_err(err)?,
            )
        };
        let source = String::from_utf8(change.source.parts["source"].bytes.clone()).map_err(err)?;
        if !self.keys.live() {
            return Err(LOCKED.into());
        }
        self.result = Some((source, facets));
        change.source.digest()
    }
}

impl Bridge {
    pub(super) fn restore(
        &self,
        id: &str,
        path: &Path,
        source: Snapshot,
        token: &str,
    ) -> Result<Draft, String> {
        let state = self.0.lock().map_err(err)?;
        let keys = state.keys.as_ref().ok_or(LOCKED)?;
        let graph = state.graph.as_ref().ok_or("Document graph unavailable")?;
        let version = keys.historical(id.parse().map_err(err)?)?;
        let journal = keys.journal()?;
        let document = journal.lookup(path)?.ok_or("Missing document binding")?;
        let (generation, _) = journal.next(document)?;
        let existing = source.draft_facets.clone();
        let (current, _, _) = graph.observe(keys, document, generation, source)?;
        supported(version.capture(), &current)?;
        let disk = disk_digest(path)?;
        let review = version.compare(&current, disk)?;
        if ticket(keys, id, &review.expected, existing.as_deref())? != token {
            return Err(STALE.into());
        }
        let mut gate = DraftGate {
            keys,
            path,
            current: &current,
            existing,
            result: None,
        };
        version.restore(&review.expected, &mut gate)?;
        gate.result.ok_or_else(|| STALE.into())
    }
}
