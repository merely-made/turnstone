use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use pandect::{AcceptAll, FacetId, NodeFacetStore};

pub const DENIZEN_BINDING: &str = "denizen.binding";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DenizenKind {
    #[default]
    Servitor,
    Agent,
    Peer,
    Scenario,
    Pack,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DenizenBinding {
    pub subject: String,
    #[serde(default)]
    pub kind: DenizenKind,
}

impl DenizenBinding {
    pub fn new(subject: impl Into<String>, kind: DenizenKind) -> Self {
        Self {
            subject: subject.into(),
            kind,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.subject.is_empty()
    }
}

pub fn write_denizen_binding(store: &mut NodeFacetStore, node: Uuid, binding: &DenizenBinding) {
    if binding.is_empty() {
        remove_denizen_binding(store, node);
        return;
    }
    let payload = json!({
        "subject": binding.subject,
        "kind": serde_json::to_value(binding.kind).unwrap_or(serde_json::Value::Null),
    });
    let _ = store.set(node, FacetId::new(DENIZEN_BINDING), payload, &AcceptAll);
}

pub fn remove_denizen_binding(store: &mut NodeFacetStore, node: Uuid) -> bool {
    store
        .remove(&node, &FacetId::new(DENIZEN_BINDING))
        .is_some()
}

#[cfg(test)]
pub fn read_denizen_binding(store: &NodeFacetStore, node: Uuid) -> Option<DenizenBinding> {
    let value = store.get(&node, &FacetId::new(DENIZEN_BINDING))?;
    parse_binding(value)
}

pub fn read_denizen_bindings(store: &NodeFacetStore) -> Vec<(Uuid, DenizenBinding)> {
    let facet = FacetId::new(DENIZEN_BINDING);
    store
        .iter()
        .filter_map(|(id, facets)| parse_binding(facets.get(&facet)?).map(|b| (*id, b)))
        .collect()
}

#[cfg(test)]
pub fn is_denizen(store: &NodeFacetStore, node: Uuid) -> bool {
    read_denizen_binding(store, node).is_some()
}

pub fn names_its_own_world(graph: &kernel::graph::Graph) -> bool {
    let facet = FacetId::new(DENIZEN_BINDING);
    graph.facets().iter().any(|(id, facets)| {
        facets
            .get(&facet)
            .and_then(|binding| binding.get("nested_log")?.as_str())
            .is_some_and(|log| !log.is_empty())
            && graph
                .get_node_by_id(*id)
                .is_none_or(|(_, node)| node.nested.is_none())
    })
}

fn parse_binding(value: &serde_json::Value) -> Option<DenizenBinding> {
    let binding: DenizenBinding = serde_json::from_value(value.clone()).ok()?;
    (!binding.is_empty()).then_some(binding)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_store() -> NodeFacetStore {
        let mut store = NodeFacetStore::new();
        write_denizen_binding(
            &mut store,
            Uuid::from_u128(0xa),
            &DenizenBinding::new("aa".repeat(32), DenizenKind::Servitor),
        );
        write_denizen_binding(
            &mut store,
            Uuid::from_u128(0xb),
            &DenizenBinding::new("bb".repeat(32), DenizenKind::Agent),
        );
        store
    }

    #[test]
    fn write_then_read_round_trips() {
        let store = sample_store();
        let bindings = read_denizen_bindings(&store);
        assert_eq!(bindings.len(), 2);
        let a = read_denizen_binding(&store, Uuid::from_u128(0xa)).unwrap();
        assert_eq!(a.subject, "aa".repeat(32));
        assert_eq!(a.kind, DenizenKind::Servitor);
        assert!(is_denizen(&store, Uuid::from_u128(0xa)));
    }

    #[test]
    fn non_denizen_node_reads_as_none() {
        let store = sample_store();
        assert!(read_denizen_binding(&store, Uuid::from_u128(0xdead)).is_none());
        assert!(!is_denizen(&store, Uuid::from_u128(0xdead)));
    }

    #[test]
    fn an_empty_binding_writes_as_a_remove() {
        let mut store = sample_store();
        write_denizen_binding(&mut store, Uuid::from_u128(0xa), &DenizenBinding::default());
        assert!(!is_denizen(&mut store, Uuid::from_u128(0xa)));
        assert_eq!(read_denizen_bindings(&store).len(), 1, "b remains");
    }

    #[test]
    fn rebind_replaces() {
        let mut store = NodeFacetStore::new();
        let id = Uuid::from_u128(0xa);
        write_denizen_binding(
            &mut store,
            id,
            &DenizenBinding::new("aa", DenizenKind::Servitor),
        );
        write_denizen_binding(
            &mut store,
            id,
            &DenizenBinding::new("aa", DenizenKind::Agent),
        );
        let binding = read_denizen_binding(&store, id).unwrap();
        assert_eq!(binding.kind, DenizenKind::Agent);
    }

    #[test]
    fn remove_un_resides() {
        let mut store = sample_store();
        assert!(remove_denizen_binding(&mut store, Uuid::from_u128(0xa)));
        assert!(!remove_denizen_binding(&mut store, Uuid::from_u128(0xa)));
        assert!(read_denizen_binding(&store, Uuid::from_u128(0xa)).is_none());
    }

    #[test]
    fn unknown_kind_loads_forward() {
        let mut store = NodeFacetStore::new();
        let id = Uuid::from_u128(0xa);
        store
            .set(
                id,
                FacetId::new(DENIZEN_BINDING),
                serde_json::json!({"subject": "aa", "kind": "oracle"}),
                &AcceptAll,
            )
            .unwrap();
        assert_eq!(
            read_denizen_binding(&store, id).unwrap().kind,
            DenizenKind::Unknown
        );
    }

    #[test]
    fn a_malformed_payload_reads_as_not_a_denizen() {
        let mut store = NodeFacetStore::new();
        let id = Uuid::from_u128(0xa);
        store
            .set(
                id,
                FacetId::new(DENIZEN_BINDING),
                serde_json::json!([1, 2]),
                &AcceptAll,
            )
            .unwrap();
        assert!(read_denizen_binding(&store, id).is_none());
        assert!(!is_denizen(&store, id));
    }
}
