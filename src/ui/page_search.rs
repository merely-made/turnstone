use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::SystemTime;

use kernel::graph::{Graph, GraphInputKey, NodeKey};

#[derive(Default)]
pub struct PageSearch {
    read_at: Option<[GraphInputKey; 4]>,
    rows: Vec<Row>,
}

struct Row {
    visited: Reverse<Option<SystemTime>>,
    page: NodeKey,
    text: Box<str>,
}

impl PageSearch {
    pub(super) fn recent_matches(
        &mut self,
        graph: &Graph,
        needle: &str,
        most: usize,
    ) -> Vec<NodeKey> {
        self.refresh(graph);
        self.rows
            .iter()
            .filter(|row| row.text.contains(needle))
            .map(|row| row.page)
            .take(most)
            .collect()
    }

    fn refresh(&mut self, graph: &Graph) {
        let now = [
            graph.structural_input_key(),
            graph.content_input_key(),
            graph.description_input_key(),
            graph.visit_input_key(),
        ];
        let held = self.read_at.replace(now);
        if held == Some(now) {
            return;
        }
        let changed = held.and_then(|held| {
            held.into_iter().try_fold(HashSet::new(), |mut pages, key| {
                pages.extend(graph.changes_since(key)?.touched());
                Some(pages)
            })
        });
        if let Some(changed) = changed {
            self.rows.retain(|row| !changed.contains(&row.page));
            self.rows
                .extend(changed.into_iter().filter_map(|page| Row::of(graph, page)));
        } else {
            self.rows = graph
                .nodes()
                .filter_map(|(page, _)| Row::of(graph, page))
                .collect();
        }
        self.rows.sort_by_key(|row| (row.visited, row.page));
    }
}

impl Row {
    fn of(graph: &Graph, page: NodeKey) -> Option<Self> {
        let address = graph.get_node(page)?.url();
        let text = [
            &graph.node_display_label(page),
            &host_of(address),
            address,
        ]
        .join("\n")
        .to_lowercase();
        Some(Self {
            visited: Reverse(graph.node_last_visited(page)),
            page,
            text: text.into(),
        })
    }
}

pub(super) fn host_of(address: &str) -> String {
    url::Url::parse(address)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scale_tests::linked_graph;
    use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta};

    fn found(search: &mut PageSearch, graph: &Graph, needle: &str) -> Vec<NodeKey> {
        let found = search.recent_matches(graph, needle, 3);
        let fresh = PageSearch::default().recent_matches(graph, needle, 3);
        assert_eq!(found, fresh, "a kept index answers as a new one does");
        found
    }

    #[test]
    fn a_kept_index_follows_visits_titles_addresses_and_removals() {
        let mut graph = linked_graph(40, 2);
        let mut search = PageSearch::default();
        let pages: Vec<NodeKey> = graph.nodes().map(|(page, _)| page).collect();
        assert_eq!(found(&mut search, &graph, "http").len(), 3);
        assert!(found(&mut search, &graph, "saturn").is_empty());

        let change = |graph: &mut Graph, step| {
            let _ = apply_graph_delta(graph, step);
        };
        change(
            &mut graph,
            GraphDelta::SetNodeTitle {
                key: pages[7],
                title: "Rings of SATURN".into(),
            },
        );
        change(
            &mut graph,
            GraphDelta::SetNodeUrl {
                key: pages[9],
                new_url: "gemini://saturn.example/".into(),
            },
        );
        let visit = |graph: &mut Graph, page: NodeKey, timestamp_ms: u64| {
            let node_id = graph.get_node(page).unwrap().id;
            change(
                graph,
                GraphDelta::ReplayTouchNodeLastVisitedById {
                    node_id,
                    timestamp_ms,
                },
            );
        };
        let later = 4_102_444_800_000;
        visit(&mut graph, pages[9], later);
        visit(&mut graph, pages[7], later + 1);
        assert_eq!(found(&mut search, &graph, "saturn"), [pages[7], pages[9]]);
        visit(&mut graph, pages[9], later + 2);
        assert_eq!(found(&mut search, &graph, "saturn"), [pages[9], pages[7]]);

        let added = add_node(
            &mut graph,
            None,
            "https://saturn.example/moons".into(),
            kernel::geometry::PortablePoint::zero(),
        );
        assert!(found(&mut search, &graph, "moons").contains(&added));
        change(&mut graph, GraphDelta::RemoveNode { key: pages[9] });
        assert!(!found(&mut search, &graph, "saturn").contains(&pages[9]));
    }

    #[test]
    fn another_graph_is_read_from_the_start() {
        let mut search = PageSearch::default();
        assert_eq!(found(&mut search, &linked_graph(5, 1), "http").len(), 3);
        assert!(found(&mut search, &Graph::new(), "http").is_empty());
    }
}
