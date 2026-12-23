use std::collections::HashMap;

use cartography::canvas::{NodeState, palette};
use sprigging::ColorF;
use uuid::Uuid;

use crate::app::App;
use crate::overmap;

use super::{SwatchActivate, SwatchModel, SwatchNode};

#[derive(Clone, Copy)]
pub struct ProjectionPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub leaf_key: u64,
    pub node_labels: bool,
    pub expand: bool,
    pub gather: fn(&App) -> SwatchModel,
}

pub const GLOSS_MINIMAP: ProjectionPreset = ProjectionPreset {
    id: "gloss.minimap",
    label: "Graph minimap",
    leaf_key: 1,
    node_labels: false,
    expand: true,
    gather: |_| SwatchModel::default(),
};

pub const OVERMAP_LINEAGE: ProjectionPreset = ProjectionPreset {
    id: "overmap.lineage",
    label: "Session overmap",
    leaf_key: 2,
    node_labels: true,
    expand: true,
    gather: overmap_gather,
};

fn overmap_gather(app: &App) -> SwatchModel {
    let graph = overmap::overmap_graph(&app.sessions);

    let mut parent_of: HashMap<Uuid, Uuid> = HashMap::new();
    let mut by_key: HashMap<kernel::graph::NodeKey, Uuid> = HashMap::new();
    for (key, node) in graph.nodes() {
        by_key.insert(key, node.id);
    }
    for rel in graph.relations() {
        if let (Some(&child), Some(&parent)) = (by_key.get(&rel.from), by_key.get(&rel.to)) {
            parent_of.entry(child).or_insert(parent);
        }
    }
    let depth_of = |mut id: Uuid| -> usize {
        let mut depth = 0usize;
        let mut hops = 0usize;
        while let Some(&parent) = parent_of.get(&id) {
            depth += 1;
            id = parent;
            hops += 1;
            if hops > 64 {
                break;
            }
        }
        depth
    };

    let mut row_at_depth: HashMap<usize, usize> = HashMap::new();
    let mut placed: Vec<(Uuid, usize, usize)> = Vec::new();
    let (mut max_depth, mut max_row) = (0usize, 0usize);
    for (_, node) in graph.nodes() {
        let depth = depth_of(node.id);
        let row = *row_at_depth
            .entry(depth)
            .and_modify(|r| *r += 1)
            .or_insert(0);
        max_depth = max_depth.max(depth);
        max_row = max_row.max(row);
        placed.push((node.id, depth, row));
    }
    let band = |t: f32| 0.12 + t * 0.62;
    let axis = |value: usize, max: usize| {
        if max == 0 {
            0.5
        } else {
            band(value as f32 / max as f32)
        }
    };

    let current_container = app
        .reading
        .scope
        .navigation
        .current()
        .filter(|v| v.place.level == crate::scope_navigation::ScopeLevel::Overmap)
        .map(|v| *v.place.graph.as_uuid())
        .or_else(|| app.container_id());
    let mut model = SwatchModel::default();
    for &(id, depth, row) in &placed {
        let (key, node) = graph.get_node_by_id(id).expect("placed from this graph");
        let session = overmap::session_of_url(node.url());
        let is_current = current_container == Some(id);
        if is_current {
            model.selected = Some(id);
        }
        model.nodes.push(SwatchNode {
            id,
            position: (axis(depth, max_depth), axis(row, max_row)),
            state: if is_current {
                NodeState::Open
            } else {
                NodeState::Idle
            },
            label: graph.node_display_label(key),
            key: session.map(|s| s.0.to_string()),
            activate: session.map(SwatchActivate::Switch),
        });
    }
    let lineage = overmap::lineage(&app.sessions);
    let label_of = |id: Uuid| {
        model
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.label.clone())
            .unwrap_or_default()
    };
    let mut relations = Vec::new();
    for rel in graph.relations() {
        let (Some(&from), Some(&to)) = (by_key.get(&rel.from), by_key.get(&rel.to)) else {
            continue;
        };
        model.edges.push((from, to));
        let session = |key| {
            graph
                .get_node(key)
                .and_then(|node| overmap::session_of_url(node.url()))
        };
        let kind = match (session(rel.from), session(rel.to)) {
            _ if rel.kind.family() == mere::profile::core::ids::FAMILY_CONTAINMENT => None,
            (Some(child), Some(parent)) => lineage
                .iter()
                .find(|(c, p, _)| *c == child && *p == parent)
                .map(|(_, _, how)| *how),
            _ => None,
        };
        let (token, words) = match kind {
            Some(how) => (how.token(), how.words()),
            None => ("contains", "contains"),
        };
        relations.push(crate::swatch_pane::SwatchRelation {
            from,
            to,
            kind: token,
            label: format!("{} {words} {}", label_of(from), label_of(to)),
        });
    }
    model.relations = relations;
    model
}

pub(super) fn state_color(state: &NodeState) -> ColorF {
    let [r, g, b] = palette::unit(palette::accent(false, *state).bg);
    ColorF { r, g, b, a: 1.0 }
}
