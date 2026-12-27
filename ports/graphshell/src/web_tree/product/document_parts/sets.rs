//! A session-local membership index. The graph stores opaque member IDs and
//! positions only. Selectors and quoted material stay in the private clips.
use super::*;
use crate::web_tree::document_parts::sets::{Index, Member, Set};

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

impl SavedProduct {
    pub(in crate::web_tree) fn clip_sets(&self) -> Result<Index, String> {
        load(self.app.as_ref().ok_or("Storage busy")?)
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
        index.sets.push(Set {
            id: Uuid::new_v4(),
            members,
        });
        write(app, &index)?;
        self.persist_operation_kind(false);
        Ok(n)
    }
}
