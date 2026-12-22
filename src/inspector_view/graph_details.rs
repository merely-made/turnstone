use std::collections::{BTreeMap, BTreeSet};

use incipit::roster::{
    display_field_name, edge_family_label, field_definition_label, relation_kind_label,
};
use kernel::graph::{FieldExtent, Graph, NodeKey, RelationTerm};
use uuid::Uuid;

use super::InspectorSection;

pub(super) fn sections(graph: &Graph, key: NodeKey, member: Uuid) -> Vec<InspectorSection> {
    let mut sections = vec![InspectorSection {
        title: "Relations".to_string(),
        rows: relation_rows(graph, key),
    }];
    let fields = attached_field_rows(graph, member);
    if !fields.is_empty() {
        sections.push(InspectorSection {
            title: "Attached fields".to_string(),
            rows: fields,
        });
    }
    sections
}

fn relation_rows(graph: &Graph, key: NodeKey) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    let mut families: BTreeMap<_, (usize, BTreeSet<&'static str>)> = BTreeMap::new();
    for (_, _, relation) in graph
        .projected_outgoing_relations(key)
        .chain(graph.projected_incoming_relations(key))
    {
        for statement in relation.payload().held_assertions() {
            if !seen.insert(statement.statement_id.as_str()) {
                continue;
            }
            let term = RelationTerm::predicate(&statement.predicate);
            let (count, kinds) = families.entry(term.family()).or_default();
            *count += 1;
            kinds.insert(relation_kind_label(&term));
        }
    }
    let mut rows = vec![("Total".to_string(), seen.len().to_string())];
    rows.extend(families.into_iter().map(|(family, (count, kinds))| {
        let kinds = kinds.into_iter().collect::<Vec<_>>().join(", ");
        (
            edge_family_label(family).to_string(),
            format!("{count}: {kinds}"),
        )
    }));
    rows
}

fn attached_field_rows(graph: &Graph, member: Uuid) -> Vec<(String, String)> {
    graphshell_host::field_inspection::field_roster(graph)
        .into_iter()
        .filter(|field| matches!(field.extent, FieldExtent::AttachedToNode(id) if id == member))
        .map(|field| {
            let state = if field.is_active() {
                "active"
            } else {
                "inactive"
            };
            (
                display_field_name(field.name.as_deref(), field.id),
                format!("{}, {state}", field_definition_label(&field.definition)),
            )
        })
        .collect()
}
