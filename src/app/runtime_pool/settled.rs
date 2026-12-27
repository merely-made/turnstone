use kernel::graph::{Graph, Node, NodeFacetStore};
use std::sync::Arc;

use crate::session::browser_node_state::BrowserNodeStates;

pub(crate) struct Settled {
    graph: Arc<Graph>,
    states: BrowserNodeStates,
    pub(crate) scene: Option<crate::scene_state::StagedScene>,
}

impl Settled {
    pub(crate) fn new(graph: Arc<Graph>, states: BrowserNodeStates) -> Self {
        Self { graph, states, scene: None }
    }

    pub(crate) fn graph(&self) -> &Arc<Graph> {
        &self.graph
    }

    pub(crate) fn web_states(&self) -> (&NodeFacetStore, &BrowserNodeStates) {
        (self.graph.facets(), &self.states)
    }
}

pub(crate) fn pages_since<'a>(graph: &'a Graph, held: Option<&Graph>) -> Vec<&'a Node> {
    let Some(held) = held else {
        return graph.nodes().map(|(_, node)| node).collect();
    };
    let mut keys: Vec<_> = graph
        .nodes()
        .filter(|(key, node)| !held.get_node(*key).is_some_and(|old| std::ptr::eq(old, *node)))
        .map(|(key, _)| key)
        .collect();
    keys.extend(
        graph
            .facets()
            .unshared_nodes(held.facets())
            .into_iter()
            .filter_map(|id| graph.get_node_key_by_id(*id)),
    );
    keys.sort_unstable();
    keys.dedup();
    keys.into_iter().filter_map(|key| graph.get_node(key)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cartography::canvas::Canvas;
    use pandect::{AcceptAll, FacetId};

    #[test]
    fn only_pages_edited_since_the_held_copy_are_named() {
        let mut canvas = Canvas::new();
        let keys: Vec<_> = (0..4)
            .map(|n| canvas.visit(&format!("https://example.com/{n}")))
            .collect();
        let id = |canvas: &Canvas, n: usize| canvas.graph().get_node(keys[n]).unwrap().id;
        assert_eq!(pages_since(canvas.graph(), None).len(), 4);
        let held = canvas.graph().clone();
        assert!(pages_since(canvas.graph(), Some(&held)).is_empty());

        let second = id(&canvas, 1);
        crate::graph_facets::edit_canvas_facets(&mut canvas, |facets| {
            facets.set(second, FacetId::new("test.owner"), 1.into(), &AcceptAll)
        })
        .unwrap()
        .unwrap();
        let third = id(&canvas, 2);
        assert!(canvas.set_node_title_for(third, "Third".into()));
        let added = canvas.visit("https://example.com/new");
        let named: Vec<_> = pages_since(canvas.graph(), Some(&held))
            .into_iter()
            .map(|node| node.id)
            .collect();
        for (page, expected) in [(keys[1], true), (keys[2], true), (added, true), (keys[0], false)] {
            let id = canvas.graph().get_node(page).unwrap().id;
            assert_eq!(named.contains(&id), expected);
        }
    }
}
