//! Turnstone's side of kept versions: the open graph, the selected Place and the shared owner.
use std::sync::Arc;
#[cfg(feature = "peers")]
use std::sync::Mutex;

use knot_document::DocumentCheckpointHooks;
#[cfg(feature = "authoring")]
pub(crate) use knot_versions::{Candidate, Offered, paired, relations, signatures, vault};
use knot_versions::Versions;

use crate::custody_binding::BoundSealer;
use crate::identity::RootIdentity;
#[cfg(feature = "authoring")]
use crate::relationship_navigation::{EditableAssertion, RelationshipEdit, RelationshipSource};

#[cfg(feature = "peers")]
pub(crate) mod group_route;

#[derive(Clone, Default)]
pub(crate) struct Bridge {
    versions: Versions,
    #[cfg(feature = "peers")]
    route: Arc<Mutex<group_route::Route>>,
}

impl std::ops::Deref for Bridge {
    type Target = Versions;
    fn deref(&self) -> &Versions {
        &self.versions
    }
}

impl Bridge {
    #[cfg(feature = "authoring")]
    pub(crate) fn at_showing(&self, node: uuid::Uuid) -> Option<Self> {
        self.versions.at_showing(node).map(|versions| Self {
            versions,
            ..self.clone()
        })
    }

    pub(crate) fn hooks(&self) -> Arc<dyn DocumentCheckpointHooks> {
        Arc::new(self.versions.clone())
    }

    pub(crate) fn unlock(
        &self,
        data: &std::path::Path,
        root: Arc<RootIdentity>,
        bound: Arc<BoundSealer>,
        principal: [u8; 32],
    ) -> Result<(), String> {
        self.close_route();
        // Tests drive exchanges directly and never reach the person's own resident.
        let devices = (!cfg!(test)).then(crate::resident_route::app);
        self.versions.unlock(data, root, bound, principal, devices)
    }

    pub(crate) fn lock(&self) {
        self.close_route();
        self.versions.lock();
    }

    fn close_route(&self) {
        #[cfg(feature = "peers")]
        if let Ok(mut route) = self.route.lock() {
            *route = Default::default();
        }
    }

    /// Shows saved note profiles on their graph nodes.
    pub(crate) fn publish_owned_facets(
        &self,
        canvas: &mut cartography::canvas::Canvas,
    ) -> Result<(), String> {
        let Some(changes) = self.versions.facets_to_publish(canvas.graph())? else {
            return Ok(());
        };
        if !changes.is_empty() {
            let facet = periplus::FacetId::new(crate::content_classes::NOTE_DOCUMENT_FACET);
            let validator = crate::content_classes::BuiltinContentClasses::new().validator;
            crate::graph_facets::try_edit_canvas_facets(canvas, |store| {
                for (node, value) in changes {
                    if let Some(value) = value {
                        store
                            .set(node, facet.clone(), value, &validator)
                            .map_err(|error| error.to_string())?;
                    } else {
                        store.remove(&node, &facet);
                    }
                }
                Ok::<_, String>(())
            })
            .map_err(|error| error.to_string())??;
        }
        self.versions.facets_published()
    }
}

/// The graph edit that carries out a confirmed relationship choice.
#[cfg(feature = "authoring")]
pub(crate) fn relationship_edit(
    choice: relations::Choice,
    source: RelationshipSource,
) -> RelationshipEdit {
    let relations::Choice {
        change,
        member,
        incoming,
        predicate,
    } = choice;
    match change {
        relations::Change::PutBack => RelationshipEdit::Add {
            source,
            member,
            incoming,
            predicate,
        },
        relations::Change::Remove { statement: id } => RelationshipEdit::Remove {
            source,
            assertion: EditableAssertion {
                id,
                member,
                incoming,
                predicate,
            },
        },
    }
}

#[cfg(test)]
pub(crate) fn connected_bridge(home: &std::path::Path) -> Bridge {
    Bridge {
        versions: knot_versions::fixture::connected_bridge(home),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_note_profile_reaches_its_graph_node() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        std::fs::write(&path, "same").unwrap();
        let bridge = connected_bridge(dir.path());
        let address: String = url::Url::from_file_path(&path).unwrap().into();
        let mut canvas = cartography::canvas::Canvas::new();
        let key = canvas.visit(&address);
        let node = canvas.graph().get_node(key).unwrap().id;
        bridge.project(uuid::Uuid::new_v4(), canvas.graph());
        bridge.accepted_edit(&path).unwrap();
        let profile = serde_json::json!({"version": 1, "format": "text/markdown"});
        let facets = knot_versions::fixture::note_facets(&bridge, &path, Some(&profile));
        let source = knot_document::KnotDocumentCheckpointSourceV1 {
            address,
            format: knot_document::DocumentFormat::Markdown,
            working: b"same".to_vec(),
            baseline: knot_document::KnotDocumentCheckpointBaselineV1::SameAsWorking,
            effects: Default::default(),
            draft_facets_dirty: true,
            draft_facets: Some(facets),
            saved_facets: None,
        };
        let ticket = bridge.prepare_save(&path, source).unwrap();
        bridge.finish_save(&ticket, true).unwrap();
        bridge.publish_owned_facets(&mut canvas).unwrap();
        let facet = periplus::FacetId::new(crate::content_classes::NOTE_DOCUMENT_FACET);
        assert_eq!(canvas.facets().get(&node, &facet), Some(&profile));
    }
}
