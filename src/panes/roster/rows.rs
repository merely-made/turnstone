use graphshell_host::field_inspection::field_roster;
use incipit::roster::{
    FieldRow, FieldRowInput, LinkRow, LinkRowInput, NodeRowInput, RosterRow, RosterTab,
    build_field_rows, build_link_rows, build_node_rows,
};
use kernel::graph::{Graph, GraphInputKey, NodeKey};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

use super::{RosterInput, SubgraphRow};

pub(crate) struct RosterRows {
    read_from: Option<[GraphInputKey; 3]>,
    generation: u64,
    parts: Vec<RosterRow>,
    pub(super) indexed: bool,
    pub(crate) nodes: Option<Vec<RosterRow>>,
    pub(crate) links: Option<Vec<LinkRow>>,
    pub(crate) fields: Option<Vec<FieldRow>>,
    pub(crate) subgraphs: Option<Vec<SubgraphRow>>,
}

impl Default for RosterRows {
    fn default() -> Self {
        Self {
            read_from: None,
            generation: 0,
            parts: Vec::new(),
            indexed: true,
            nodes: Some(Vec::new()),
            links: Some(Vec::new()),
            fields: Some(Vec::new()),
            subgraphs: Some(Vec::new()),
        }
    }
}

impl RosterRows {
    pub(crate) fn set_parts(&mut self, parts: Vec<RosterRow>) {
        if parts != self.parts {
            self.parts = parts;
            self.nodes = None;
        }
    }
    pub(super) fn is_part(&self, id: Uuid) -> bool {
        self.parts.iter().any(|p| p.member == id)
    }
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn count(&self, tab: RosterTab) -> Option<usize> {
        match tab {
            RosterTab::Nodes => self.nodes.as_ref().map(Vec::len),
            RosterTab::Links => self.links.as_ref().map(Vec::len),
            RosterTab::Subgraphs => self.subgraphs.as_ref().map(Vec::len),
            RosterTab::Fields => self.fields.as_ref().map(Vec::len),
        }
    }

    pub(super) fn clear(&mut self) {
        if self.indexed || self.read_from.is_some() {
            *self = Self {
                generation: self.generation + 1,
                indexed: false,
                ..Self::default()
            };
        }
    }

    pub(super) fn read(&mut self, input: &RosterInput<'_>, tab: RosterTab) {
        let graph = input.canvas.graph();
        let key = [
            graph.structural_input_key(),
            graph.content_input_key(),
            graph.description_input_key(),
        ];
        let moved = self.read_from.replace(key) != Some(key);
        self.indexed = input.subgraphs.is_some();
        if moved && tab != RosterTab::Nodes {
            self.nodes = None;
        }
        if moved && tab != RosterTab::Links {
            self.links = None;
        }
        let changed = match tab {
            RosterTab::Nodes if moved || self.nodes.is_none() => {
                let mut next = node_rows(graph);
                next.extend_from_slice(&self.parts);
                keep(&mut self.nodes, next)
            },
            RosterTab::Links if moved || self.links.is_none() => {
                keep(&mut self.links, link_rows(graph))
            },
            RosterTab::Nodes | RosterTab::Links => false,
            RosterTab::Fields => keep(&mut self.fields, field_rows(graph)),
            RosterTab::Subgraphs => keep(
                &mut self.subgraphs,
                input
                    .subgraphs
                    .map(|index| index.rows(input.canvas))
                    .unwrap_or_default(),
            ),
        };
        self.generation += u64::from(changed);
    }
}

fn keep<T: PartialEq>(held: &mut Option<Vec<T>>, next: Vec<T>) -> bool {
    let changed = held.as_ref() != Some(&next);
    if changed {
        *held = Some(next);
    }
    changed
}

pub(crate) fn node_rows(graph: &Graph) -> Vec<RosterRow> {
    build_node_rows(
        graph
            .nodes()
            .map(|(key, node)| NodeRowInput {
                member: node.id,
                title: graph.node_display_label(key),
                url: node.url().to_owned(),
                content_type: node.media_type.clone(),
            })
            .collect(),
    )
}

struct LinkEnd {
    member: Uuid,
    title: Arc<str>,
    url: Arc<str>,
}

fn link_rows(graph: &Graph) -> Vec<LinkRow> {
    let ends: HashMap<NodeKey, LinkEnd> = graph
        .nodes()
        .map(|(key, node)| {
            let end = LinkEnd {
                member: node.id,
                title: graph.node_display_label(key).into(),
                url: node.url().into(),
            };
            (key, end)
        })
        .collect();
    let mut inputs = Vec::new();
    for (from_key, _) in graph.nodes() {
        let from = &ends[&from_key];
        for (to_key, _, relation) in graph.projected_outgoing_relations(from_key) {
            let Some(to) = ends.get(&to_key) else {
                continue;
            };
            for statement in relation.payload().held_assertions() {
                inputs.push(LinkRowInput {
                    from: from.member,
                    to: to.member,
                    assertion_id: statement.statement_id.clone(),
                    source_title: from.title.clone(),
                    source_url: from.url.clone(),
                    target_title: to.title.clone(),
                    target_url: to.url.clone(),
                    kind: kernel::graph::RelationTerm::predicate(&statement.predicate),
                    source_label: statement.label.clone(),
                    editable: false,
                });
            }
        }
    }
    build_link_rows(inputs)
}

fn field_rows(graph: &Graph) -> Vec<FieldRow> {
    build_field_rows(
        field_roster(graph)
            .into_iter()
            .map(|field| FieldRowInput {
                hidden: !field.is_active(),
                id: field.id,
                name: field.name,
                definition: field.definition,
                extent: field.extent,
                selected: false,
                strength: 1.0,
            })
            .collect(),
    )
}
