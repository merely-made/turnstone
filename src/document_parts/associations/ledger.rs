//! A private ledger is a resource with no surface, not a facet on a
//! nonexistent page. Resource writes already participate in the Graphshell
//! journal, including snapshots, undo and checked replay on older hosts.
use super::{FacetId, Graph, SUBJECT};
use kernel::graph::apply::{GraphDelta, GraphDeltaResult, apply_graph_delta};
use mere::model::{PersistedResourceFacet, PersistedResourceRecord};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

const ADDRESS: &str = "urn:turnstone:private:document-parts:v1";

pub(super) fn held<'a>(graph: &'a Graph, facet: &str) -> Option<&'a Value> {
    let id = FacetId::new(facet);
    graph
        .resource_facets()
        .get(&periplus::resource_id(ADDRESS), &id)
        // Prior private snapshots used one detached surface subject. Read
        // each field independently until its first explicit edit. An empty
        // ledger is a value: undo must not resurrect a legacy entry.
        .or_else(|| graph.facets().get(&SUBJECT, &id))
}

pub(super) fn read<T: DeserializeOwned>(graph: &Graph, facet: &str) -> Result<Vec<T>, String> {
    held(graph, facet)
        .map(|v| serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(Vec::new()))
}

/// Prepare under the personal author, before the journal temporarily
/// installs the writer. Never replace the whole surface facet store.
pub struct LedgerEdit {
    facet: &'static str,
    expected: Option<Value>,
    value: Value,
}

impl LedgerEdit {
    pub(super) fn new(
        graph: &Graph,
        facet: &'static str,
        entries: impl Serialize,
    ) -> Result<Self, String> {
        Ok(Self {
            facet,
            expected: held(graph, facet).cloned(),
            value: serde_json::to_value(entries).map_err(|e| e.to_string())?,
        })
    }

    pub fn apply(self, graph: &mut Graph) -> Result<(), String> {
        if self.expected.as_ref() != held(graph, self.facet) {
            return Err("Private references changed · reopen before editing".into());
        }
        let resource_id = periplus::resource_id(ADDRESS);
        let mut record =
            graph
                .resource_record(resource_id)
                .unwrap_or_else(|| PersistedResourceRecord {
                    canonical_iri: ADDRESS.into(),
                    facets: vec![],
                });
        record.facets.retain(|entry| entry.facet != self.facet);
        record.facets.push(PersistedResourceFacet {
            facet: self.facet.into(),
            value_json: self.value.to_string(),
        });
        let change = GraphDelta::ReplaySetResourceRecordById {
            resource_id,
            record: Some(record),
        };
        if let GraphDeltaResult::Refused(reason) = apply_graph_delta(graph, change) {
            return Err(format!("Private reference refused: {reason:?}"));
        }
        if graph
            .resource_facets()
            .get(&resource_id, &FacetId::new(self.facet))
            != Some(&self.value)
        {
            return Err("Private reference was not recorded".into());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) fn restart(graph: &mut Graph, update: impl FnOnce(&mut Graph)) {
    use kernel::graph::capture::{
        replay_captured_deltas_onto_checked, set_captured_delta_hook, with_isolated_capture,
    };
    use std::sync::{Arc, Mutex};
    let mut recovered = graph.clone();
    let log = Arc::new(Mutex::new(vec![]));
    let sink = log.clone();
    with_isolated_capture(|| {
        set_captured_delta_hook(Some(Arc::new(move |delta| {
            sink.lock().unwrap().push(delta.clone())
        })));
        update(graph);
    });
    let wire = serde_json::to_vec(&*log.lock().unwrap()).unwrap();
    let edits: Vec<_> = serde_json::from_slice(&wire).unwrap();
    assert!(!edits.is_empty());
    replay_captured_deltas_onto_checked(&mut recovered, edits).unwrap();
    assert_eq!(
        serde_json::to_value(graph.to_snapshot()).unwrap(),
        serde_json::to_value(recovered.to_snapshot()).unwrap()
    );
    *graph = Graph::try_from_snapshot(&recovered.to_snapshot()).unwrap();
}

#[test]
fn legacy_empty_and_stale_edits_do_not_overwrite_private_records() {
    use periplus::AcceptAll;
    let mut g = Graph::new();
    let mut old = g.facets().clone();
    old.set(
        SUBJECT,
        FacetId::new("legacy"),
        serde_json::json!(["earlier"]),
        &AcceptAll,
    )
    .unwrap();
    g.install_facets(old).unwrap();
    assert_eq!(read::<String>(&g, "legacy").unwrap(), ["earlier"]);
    let stale = LedgerEdit::new(&g, "legacy", ["lost"]).unwrap();
    let other = LedgerEdit::new(&g, "other", ["unrelated"]).unwrap();
    LedgerEdit::new(&g, "legacy", Vec::<String>::new())
        .unwrap()
        .apply(&mut g)
        .unwrap();
    other.apply(&mut g).unwrap();
    assert!(stale.apply(&mut g).is_err());
    assert!(read::<String>(&g, "legacy").unwrap().is_empty());
    assert_eq!(read::<String>(&g, "other").unwrap(), ["unrelated"]);
    assert_eq!(g.node_count(), 0);
}
