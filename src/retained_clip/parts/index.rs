//! Private association journal. Persist beside the owner's graph, never in
//! an invited projection. Capture, graph acknowledgement and set membership
//! are independent; retrying an attachment does not call a reader.
use super::*;
use graphshell_host::coop::parts::{Key, Person};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub id: ManifestId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    pub id: Uuid,
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: ManifestId,
    pub request: Uuid,
    pub graph: String,
    pub members: Vec<(String, Target)>,
    pub attached: bool,
    positions: Vec<usize>,
}

/// Kept only in this custodian's sealed journal. The invitation is a
/// credential, not the identity of the retained contribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuestScope {
    pub graph: Uuid,
    pub owner: Person,
    pub recipient: Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GuestClip {
    pub scope: GuestScope,
    pub key: Key,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    entries: Vec<Entry>,
    sets: Vec<Set>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deposits: Vec<(GuestClip, ManifestId)>,
}

impl Index {
    pub(super) fn record_deposit(&mut self, clip: GuestClip, id: ManifestId) {
        self.deposits.retain(|(existing, _)| *existing != clip);
        self.deposits.push((clip, id));
    }

    pub(crate) fn deposits(&self, scope: GuestScope) -> BTreeMap<Key, ManifestId> {
        self.deposits
            .iter()
            .filter(|(clip, _)| clip.scope == scope)
            .map(|(clip, id)| (clip.key, *id))
            .collect()
    }

    pub(super) fn matches_deposit(&self, clip: GuestClip, id: ManifestId) -> bool {
        self.deposits.contains(&(clip, id))
    }

    /// Save successful groups incrementally even when another edition failed.
    /// Re-delivery of the same request is idempotent, including after ack.
    pub fn record(
        &mut self,
        request: Uuid,
        graph: &str,
        captures: &[Capture],
        retained: &Retained,
    ) -> Result<(), String> {
        let targets = captures
            .iter()
            .map(|c| c.target.clone())
            .collect::<Vec<_>>();
        self.record_targets(request, graph, &targets, retained)
    }
    pub(super) fn count(&self, request: Uuid) -> usize {
        self.entries
            .iter()
            .filter(|e| e.request == request)
            .map(|e| e.members.len())
            .sum()
    }
    pub(super) fn record_targets(
        &mut self,
        request: Uuid,
        graph: &str,
        captures: &[Target],
        retained: &Retained,
    ) -> Result<(), String> {
        if graph.trim().is_empty() || request.is_nil() || retained.members.is_empty() {
            return Err("Missing destination, request or retained members".into());
        }
        let mut members = vec![];
        let mut positions = Vec::new();
        for (position, name) in &retained.members {
            let capture = captures
                .get(*position)
                .ok_or("Selection changed during capture")?;
            if name != &format!("member-{}", members.len())
                || positions.last().is_some_and(|pos| *pos >= *position)
            {
                return Err("Clip member order or identity changed".into());
            }
            members.push((name.clone(), capture.clone()));
            positions.push(*position);
        }
        let edition = &members[0].1.edition;
        let expected: Vec<_> = captures
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (&c.edition == edition).then_some(i))
            .collect();
        if expected != positions {
            return Err("Capture must name exactly one complete source edition".into());
        }
        for prior in &self.entries {
            if request == prior.request && graph != prior.graph {
                return Err("Capture belongs to another graph".into());
            }
            if prior.id == retained.id
                || (prior.request == request
                    && prior
                        .members
                        .first()
                        .is_some_and(|(_, target)| &target.edition == edition))
            {
                if prior.id == retained.id
                    && prior.request == request
                    && prior.positions == positions
                    && prior.members == members
                {
                    return Ok(());
                }
                return Err("Conflicting capture retry".into());
            }
        }
        self.entries.push(Entry {
            id: retained.id,
            request,
            graph: graph.into(),
            members,
            positions,
            attached: false,
        });
        Ok(())
    }

    pub fn attached(&mut self, id: ManifestId, graph: &str) -> Result<(), String> {
        let item = self
            .entries
            .iter_mut()
            .find(|e| e.id == id && e.graph == graph)
            .ok_or("No retained clip for this destination")?;
        item.attached = true;
        Ok(())
    }
    pub fn pending(&self, graph: &str) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| !e.attached && e.graph == graph)
            .collect()
    }
    pub fn clips_from_here(&self, resource: &str) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| {
                e.members
                    .first()
                    .is_some_and(|(_, target)| target.edition.resource == resource)
            })
            .collect()
    }
    pub fn show_in_source(&self, id: ManifestId, name: &str) -> Option<&Target> {
        self.entries
            .iter()
            .find(|e| e.id == id)?
            .members
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t)
    }
    pub fn entry(&self, id: ManifestId, graph: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id && e.graph == graph)
    }

    /// An older native clip may predate this journal. Record only the part
    /// inventory already retained, never its private backing or a second copy.
    pub(super) fn register_clip(
        &mut self,
        graph: &str,
        id: ManifestId,
        clip: &PortableClipV1,
    ) -> Result<(), String> {
        if graph.trim().is_empty() || self.entries.iter().any(|e| e.id == id) {
            return Err("Clip belongs to a different Map".into());
        }
        let edition = Edition::new(
            clip.source.owner.as_deref().unwrap_or("turnstone"),
            &clip.source.entity,
            clip.source.revision.as_ref().unwrap_or(&clip.capture_id),
            "retained-clip/v1",
        );
        let mut members = Vec::new();
        for part in &clip.parts {
            let target = clip
                .anchors
                .iter()
                .find_map(|a| {
                    (a.units == "document-target/v1"
                        && a.source == edition.resource
                        && a.evidence["member"].as_str() == Some(part.name.as_str()))
                    .then(|| serde_json::from_value::<Target>(a.selector.clone()).ok())
                    .flatten()
                    .filter(|t| {
                        t.edition.resource == edition.resource
                            && t.edition.revision == edition.revision
                    })
                })
                .unwrap_or_else(|| Target::part(&edition, &part.name));
            members.push((part.name.clone(), target));
        }
        if members.is_empty() {
            return Err("Clip has no retained members".into());
        }
        self.entries.push(Entry {
            id,
            request: Uuid::new_v4(),
            graph: graph.into(),
            positions: (0..members.len()).collect(),
            members,
            attached: true,
        });
        Ok(())
    }

    pub(super) fn group_nodes(&mut self, graph: &str, ids: &[ManifestId]) -> Result<Set, String> {
        let mut members = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for &id in ids {
            if !seen.insert(id) {
                continue;
            }
            let entry = self.entry(id, graph).ok_or("Clip missing from this Map")?;
            members.extend(entry.members.iter().map(|(name, _)| Member {
                id,
                name: name.clone(),
            }));
        }
        if members.len() < 2 {
            return Err("Select at least two clips or members to group".into());
        }
        if let Some(existing) = self.sets.iter().find(|s| s.members == members) {
            return Ok(existing.clone());
        }
        self.group(Uuid::new_v4(), members).cloned()
    }
    /// A completed pull keeps the user's interleaved order, not grouping order.
    pub fn complete_set(&mut self, request: Uuid, expected_members: usize) -> Result<&Set, String> {
        let mut ordered = BTreeMap::new();
        for entry in self.entries.iter().filter(|e| e.request == request) {
            for (pos, (name, _)) in entry.positions.iter().zip(&entry.members) {
                if ordered
                    .insert(
                        *pos,
                        Member {
                            id: entry.id,
                            name: name.clone(),
                        },
                    )
                    .is_some()
                {
                    return Err("Duplicate selection position".into());
                }
            }
        }
        if !ordered.keys().copied().eq(0..expected_members) {
            return Err("Some selections have not been retained".into());
        }
        self.group(request, ordered.into_values().collect())
    }
    pub fn group(&mut self, id: Uuid, members: Vec<Member>) -> Result<&Set, String> {
        if id.is_nil()
            || members.is_empty()
            || members
                .iter()
                .any(|m| self.show_in_source(m.id, &m.name).is_none())
        {
            return Err("Missing or unknown set member".into());
        }
        if let Some(i) = self.sets.iter().position(|s| s.id == id) {
            if self.sets[i].members != members {
                return Err("Set identity already in use".into());
            }
            return Ok(&self.sets[i]);
        }
        self.sets.push(Set { id, members });
        self.sets.last().ok_or_else(|| "Missing set".into())
    }
    pub fn sets(&self) -> &[Set] {
        &self.sets
    }
    pub fn ungroup(&mut self, id: Uuid) {
        self.sets.retain(|s| s.id != id);
    }
}
