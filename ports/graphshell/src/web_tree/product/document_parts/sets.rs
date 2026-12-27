//! A session-local membership index. The graph stores opaque member IDs and
//! positions only. Selectors and quoted material stay in the private clips.
use super::*;
use crate::web_tree::document_parts::sets::{Entry, Index, Member, Set, resource_key};

const SCHEMA: &str = "turnstone.document-sets/v1";

fn key() -> Result<pandect::ViewKey, String> {
    pandect::ViewKey::new("turnstone-parts", "sets").map_err(|e| e.to_string())
}

pub(super) fn load(app: &App) -> Result<Index, String> {
    match app.host.graph_session().view(&key()?) {
        None => Ok(Index::default()),
        Some(state) => state
            .decode(SCHEMA)
            .ok_or_else(|| "Unrecognized clip set index".to_string()),
    }
}

pub(super) fn write(app: &mut App, index: &Index) -> Result<(), String> {
    let value = pandect::ViewState::encode(SCHEMA, index).map_err(|e| e.to_string())?;
    let author = mere::model::author::Author::person(app.host.selected_persona().persona.clone())
        .via("turnstone-parts");
    app.host
        .graph_session_mut()
        .set_view_now(author, key()?, value)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// A pending record contains only captured resource handles, positions and
/// authority checks. Retry never reopens a source or reads private payloads.
fn attach(app: &mut App, index: &mut Index, request: Uuid) -> Result<Uuid, String> {
    let owner = resource_key(&app.host.selected_persona().persona);
    let mut ordered = std::collections::BTreeMap::new();
    let expected = index
        .pending
        .iter()
        .find(|p| p.request == request)
        .ok_or("No saved request")?
        .expected;
    let mut sources = vec![];
    let mut positions = std::collections::BTreeSet::new();
    for pending in index.pending.iter().filter(|p| p.request == request) {
        if pending.owner != owner
            || pending.expected != expected
            || pending.positions.is_empty()
            || !matches!(
                mere_document_lanes::retained_clip::request(&pending.clip),
                Ok(Some(mere_document_lanes::retained_clip::ClipRequest::Read(
                    _
                )))
            )
        {
            return Err("Attachment request does not match this owner or selection".into());
        }
        let graph = app.host.graph();
        let source = graph
            .get_node_by_id(pending.source)
            .filter(|(_, n)| resource_key(n.url()) == pending.resource)
            .or_else(|| {
                graph
                    .nodes()
                    .find(|(_, n)| resource_key(n.url()) == pending.resource)
            })
            .map(|(_, n)| n.id)
            .ok_or("Kept privately · restore original source and choose Source to retry")?;
        if pending
            .positions
            .iter()
            .any(|&i| i >= expected || !positions.insert(i))
        {
            return Err("Invalid selection order in pending clip".into());
        }
        sources.push((source, pending));
    }
    let mut entries = vec![];
    for (source, pending) in sources {
        let member = app
            .host
            .create_clip_address(source, &pending.clip)
            .map_err(|e| format!("Kept privately · choose Source to retry attachment: {e}"))?;
        for (position, &i) in pending.positions.iter().enumerate() {
            ordered.insert(
                i,
                Member {
                    clip: member,
                    position,
                },
            );
        }
        entries.push(Entry {
            source,
            clip: member,
            count: pending.positions.len(),
            resource: Some(pending.resource),
        });
    }
    let node = ordered.values().next().ok_or("No captured members")?.clip;
    if ordered.len() == expected && expected > 1 && !index.sets.iter().any(|s| s.id == request) {
        index.sets.push(Set {
            id: request,
            members: ordered.into_values().collect(),
        });
    }
    for entry in entries {
        if !index.entries.iter().any(|e| e.clip == entry.clip) {
            index.entries.push(entry);
        }
    }
    index.pending.retain(|p| p.request != request);
    write(app, index)?;
    Ok(node)
}
/// The persisted recovery rows and the in-memory Map must both permit retry.
/// Failed writes may leave a node in memory. It is addressed by the *same*
/// retained manifest, so a second attempt asserts the edge idempotently.
pub(super) async fn attach_and_save(
    app: &mut App,
    index: &mut Index,
    request: Uuid,
    selected: &Cell<Option<Uuid>>,
) -> Result<NodeMetadata, String> {
    let recovery = index.pending.clone();
    let node = attach(app, index, request)?;
    match persist_intake(app, node, now_secs()).await {
        Ok(saved) => {
            selected.set(Some(node));
            Ok(saved)
        },
        Err(error) => {
            index.pending = recovery;
            write(app, index).map_err(|e| {
                format!("Kept privately · graph write failed: {error} · reload to retry: {e}")
            })?;
            Err(format!(
                "Kept privately · graph write failed: {error} · retry with Clips here"
            ))
        },
    }
}

impl SavedProduct {
    pub(in crate::web_tree) fn retry_parts(&mut self, source: Uuid) -> Result<bool, String> {
        self.view_only()?;
        if self.saving || self.pending_operation.is_some() {
            return Err("Wait for the current save first".into());
        }
        let app = self.app.as_mut().ok_or("No collection")?;
        let mut index = load(app)?;
        let resource = resource_key(
            app.host
                .graph()
                .get_node_by_id(source)
                .ok_or("Source missing")?
                .1
                .url(),
        );
        let owner = resource_key(&app.host.selected_persona().persona);
        let Some(request) = index
            .pending
            .iter()
            .find(|p| p.owner == owner && p.resource == resource)
            .map(|p| p.request)
        else {
            return Ok(false);
        };
        let mut app = self.app.take().ok_or("Storage busy")?;
        self.saving = true;
        self.save_state = "saving";
        let completed = self.completed.clone();
        let selected = self.clip_member.clone();
        self.spawn_storage_task(async move {
            let result = attach_and_save(&mut app, &mut index, request, &selected).await;
            *completed.borrow_mut() = Some((app, CompletedEdit::Intake, result));
        });
        Ok(true)
    }
    pub(in crate::web_tree) fn clip_sets(&self) -> Result<Index, String> {
        load(self.app.as_ref().ok_or("Storage busy")?)
    }

    pub(in crate::web_tree) fn ungroup_clips(
        &mut self,
        group: Uuid,
        member: Uuid,
    ) -> Result<(), String> {
        self.view_only()?;
        if self.saving || self.pending_operation.is_some() {
            return Err("Wait for the current save first".into());
        }
        let app = self.app.as_mut().ok_or("Collection unavailable")?;
        let mut index = load(app)?;
        let i = index
            .sets
            .iter()
            .position(|s| s.id == group && s.members.iter().any(|m| m.clip == member))
            .ok_or("Set changed")?;
        index.sets.remove(i);
        write(app, &index)?;
        self.persist_operation_kind(false);
        Ok(())
    }
    pub(in crate::web_tree) fn group_clips(
        &mut self,
        selected: Vec<Uuid>,
    ) -> Result<usize, String> {
        self.view_only()?;
        if self.saving || self.pending_operation.is_some() {
            return Err("Wait for the current save before grouping".into());
        }
        let app = self.app.as_mut().ok_or("Collection unavailable")?;
        let mut index = load(app)?;
        let mut members = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for id in selected.into_iter().filter(|id| seen.insert(*id)) {
            let (_, node) = app
                .host
                .graph()
                .get_node_by_id(id)
                .ok_or("Clip was removed")?;
            if !matches!(
                mere_document_lanes::retained_clip::request(node.url()),
                Ok(Some(mere_document_lanes::retained_clip::ClipRequest::Read(
                    _
                )))
            ) {
                return Err("Select retained clips to group them".into());
            }
            let count = index
                .entries
                .iter()
                .find(|row| row.clip == id)
                .map_or(1, |row| row.count);
            members.extend((0..count).map(|position| Member { clip: id, position }));
        }
        if seen.len() < 2 {
            return Err("Choose at least two existing clips for a set".into());
        }
        let n = members.len();
        if index.sets.iter().any(|s| s.members == members) {
            return Ok(n);
        }
        index.sets.push(Set {
            id: Uuid::new_v4(),
            members,
        });
        write(app, &index)?;
        self.persist_operation_kind(false);
        Ok(n)
    }
}
