use crate::session::manifest_store::ManifestStore;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{self as graph_apply, GraphDelta, apply_graph_delta};
use kernel::graph::{Graph, NodeKey};
use mere::profile::core::ids as core_ids;
use std::collections::HashMap;

use crate::panes::SessionId;

const SESSION_URL_PREFIX: &str = "mere://session/";

pub fn session_url(id: SessionId) -> String {
    format!("{SESSION_URL_PREFIX}{}", id.0)
}

pub fn session_of_url(url: &str) -> Option<SessionId> {
    let raw = url.strip_prefix(SESSION_URL_PREFIX)?;
    uuid::Uuid::parse_str(raw).ok().map(SessionId)
}

pub fn overmap_graph(sessions: &ManifestStore) -> Graph {
    let mut graph = Graph::new();
    let mut key_of: HashMap<SessionId, NodeKey> = HashMap::new();
    let mut container_key: HashMap<uuid::Uuid, NodeKey> = HashMap::new();

    for (id, manifest) in sessions.iter() {
        let container = *manifest.root_graph_id.as_uuid();
        if let Some(&key) = container_key.get(&container) {
            key_of.insert(id, key);
            continue;
        }
        let key = graph_apply::add_node(
            &mut graph,
            Some(container),
            session_url(id),
            Default::default(),
        );
        let label = manifest
            .display_name
            .clone()
            .unwrap_or_else(|| id.0.to_string()[..8].to_string());
        let _ = apply_graph_delta(&mut graph, GraphDelta::SetNodeTitle { key, title: label });
        key_of.insert(id, key);
        container_key.insert(container, key);
    }

    for (id, manifest) in sessions.iter() {
        let Some(&child) = key_of.get(&id) else {
            continue;
        };
        if let Some(parent) = manifest.parent_session
            && let Some(&parent_key) = key_of.get(&parent)
        {
            let _ = graph_apply::assert_relation(
                &mut graph,
                child,
                parent_key,
                RelationClaim::of(core_ids::REL_PROVENANCE_COPIED_FROM),
            );
        }
        if let Some(picked) = &manifest.picked_from
            && let Some(&source_key) = key_of.get(&picked.session)
        {
            let _ = graph_apply::assert_relation(
                &mut graph,
                child,
                source_key,
                RelationClaim::of(core_ids::REL_PROVENANCE_COPIED_FROM),
            );
        }
        for sub in &manifest.sub_graph_refs {
            if let Some(&sub_key) = container_key.get(sub.as_uuid()) {
                let _ = graph_apply::assert_relation(
                    &mut graph,
                    child,
                    sub_key,
                    RelationClaim::of(core_ids::REL_CONTAINMENT_COLLECTION_MEMBER),
                );
            }
        }
    }
    graph
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lineage {
    Fork,
    Pick,
}

impl Lineage {
    pub fn token(self) -> &'static str {
        match self {
            Self::Fork => "forked-from",
            Self::Pick => "picked-from",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Fork => "forked from",
            Self::Pick => "picked from",
        }
    }
}

pub fn lineage(sessions: &ManifestStore) -> Vec<(SessionId, SessionId, Lineage)> {
    let mut links = Vec::new();
    for (id, manifest) in sessions.iter() {
        if let Some(parent) = manifest.parent_session {
            links.push((id, parent, Lineage::Fork));
        }
        if let Some(picked) = &manifest.picked_from {
            links.push((id, picked.session, Lineage::Pick));
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panes::GraphId;
    use pandect::GraphSessionManifest;

    fn store_with(sessions: Vec<GraphSessionManifest>) -> ManifestStore {
        let mut store = ManifestStore::new();
        for m in sessions {
            store.insert(m);
        }
        store
    }

    #[test]
    fn a_picked_off_part_draws_picked_from_lineage_beside_a_fork() {
        let donor = SessionId::new();
        let fork = SessionId::new();
        let picked = SessionId::new();
        let donor_m =
            GraphSessionManifest::new(donor, GraphId::from_uuid(uuid::Uuid::from_u128(0xd0)));
        let mut fork_m =
            GraphSessionManifest::new(fork, GraphId::from_uuid(uuid::Uuid::from_u128(0xf0)));
        fork_m.parent_session = Some(donor);
        let mut picked_m =
            GraphSessionManifest::new(picked, GraphId::from_uuid(uuid::Uuid::from_u128(0xe0)));
        picked_m.picked_from = Some(pandect::PickedFrom {
            session: donor,
            at: 0,
            container: uuid::Uuid::from_u128(0xd0),
        });
        let graph = overmap_graph(&store_with(vec![donor_m, fork_m, picked_m]));
        let (donor_key, _) = graph.get_node_by_id(uuid::Uuid::from_u128(0xd0)).unwrap();
        let (fork_key, _) = graph.get_node_by_id(uuid::Uuid::from_u128(0xf0)).unwrap();
        let (picked_key, _) = graph.get_node_by_id(uuid::Uuid::from_u128(0xe0)).unwrap();
        let edges: Vec<_> = graph
            .relations()
            .map(|relation| (relation.from, relation.to))
            .collect();
        assert_eq!(edges.len(), 2, "{edges:?}");
        assert!(edges.contains(&(fork_key, donor_key)));
        assert!(edges.contains(&(picked_key, donor_key)));
        let store = store_with(vec![
            GraphSessionManifest::new(donor, GraphId::from_uuid(uuid::Uuid::from_u128(0xd0))),
            {
                let mut m = GraphSessionManifest::new(
                    fork,
                    GraphId::from_uuid(uuid::Uuid::from_u128(0xf0)),
                );
                m.parent_session = Some(donor);
                m
            },
            {
                let mut m = GraphSessionManifest::new(
                    picked,
                    GraphId::from_uuid(uuid::Uuid::from_u128(0xe0)),
                );
                m.picked_from = Some(pandect::PickedFrom {
                    session: donor,
                    at: 0,
                    container: uuid::Uuid::from_u128(0xd0),
                });
                m
            },
        ]);
        let mut links = lineage(&store);
        links.sort_by_key(|(child, _, _)| child.0);
        let mut expected = vec![(fork, donor, Lineage::Fork), (picked, donor, Lineage::Pick)];
        expected.sort_by_key(|(child, _, _)| child.0);
        assert_eq!(links, expected);
    }

    #[test]
    fn sessions_project_as_container_nodes_with_lineage() {
        let donor = SessionId::new();
        let fork = SessionId::new();
        let donor_container = GraphId::from_uuid(uuid::Uuid::from_u128(0xd0));
        let fork_container = GraphId::from_uuid(uuid::Uuid::from_u128(0xf0));
        let mut donor_m = GraphSessionManifest::new(donor, donor_container);
        donor_m.display_name = Some("home".to_string());
        let mut fork_m = GraphSessionManifest::new(fork, fork_container);
        fork_m.parent_session = Some(donor);

        let graph = overmap_graph(&store_with(vec![donor_m, fork_m]));
        assert_eq!(graph.nodes().count(), 2);
        let (donor_key, donor_node) = graph
            .get_node_by_id(uuid::Uuid::from_u128(0xd0))
            .expect("donor keyed by container");
        assert_eq!(donor_node.url(), session_url(donor));
        assert_eq!(session_of_url(donor_node.url()), Some(donor));
        assert_eq!(graph.node_display_label(donor_key), "home");
        let lineage: Vec<_> = graph.relations().collect();
        assert_eq!(lineage.len(), 1);
        let (fork_key, _) = graph.get_node_by_id(uuid::Uuid::from_u128(0xf0)).unwrap();
        assert_eq!(lineage[0].from, fork_key);
        assert_eq!(lineage[0].to, donor_key);
    }

    #[test]
    fn a_label_less_session_titles_by_id_prefix() {
        let id = SessionId::new();
        let m = GraphSessionManifest::new(id, GraphId::from_uuid(uuid::Uuid::from_u128(0xa1)));
        let graph = overmap_graph(&store_with(vec![m]));
        let (key, _) = graph.get_node_by_id(uuid::Uuid::from_u128(0xa1)).unwrap();
        assert_eq!(
            graph.node_display_label(key),
            id.0.to_string()[..8].to_string()
        );
    }

    #[test]
    fn session_of_url_rejects_foreign_urls() {
        assert!(session_of_url("https://example.com").is_none());
        assert!(session_of_url("mere://session/not-a-uuid").is_none());
    }

    #[test]
    fn duplicate_container_ids_collapse_rather_than_corrupt() {
        let shared = GraphId::from_uuid(uuid::Uuid::from_u128(0xcc));
        let a = GraphSessionManifest::new(SessionId::new(), shared);
        let b = GraphSessionManifest::new(SessionId::new(), shared);
        let graph = overmap_graph(&store_with(vec![a, b]));
        assert_eq!(graph.nodes().count(), 1, "first-seen wins; no corruption");
    }
}
