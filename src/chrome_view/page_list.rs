use std::collections::HashSet;
use std::rc::Rc;

use kernel::graph::{Graph, GraphInputKey};
use uuid::Uuid;

pub(super) type PageEntry = (Uuid, String, bool);

const EAGER_PAGES: usize = 4096;

#[derive(Default)]
pub(super) struct PageList {
    built_for: Option<(GraphInputKey, GraphInputKey, HashSet<Uuid>)>,
    entries: Rc<Vec<PageEntry>>,
}

impl PageList {
    pub(super) fn refresh(
        &mut self,
        graph: Option<&Graph>,
        arranged: HashSet<Uuid>,
        listed: bool,
    ) -> Rc<Vec<PageEntry>> {
        let Some(graph) = graph else {
            *self = Self::default();
            return self.entries.clone();
        };
        let key = (
            graph.structural_input_key(),
            graph.content_input_key(),
            arranged,
        );
        let another_map = self
            .built_for
            .as_ref()
            .is_none_or(|(structure, _, _)| !structure.same_source(key.0));
        if self.built_for.as_ref() != Some(&key)
            && (listed || another_map || graph.node_count() <= EAGER_PAGES)
        {
            self.entries = Rc::new(entries(graph, &key.2));
            self.built_for = Some(key);
        }
        self.entries.clone()
    }
}

fn entries(graph: &Graph, arranged: &HashSet<Uuid>) -> Vec<PageEntry> {
    let mut pages: Vec<PageEntry> = graph
        .nodes()
        .map(|(_, node)| {
            let title = if node.title.trim().is_empty() {
                node.url()
            } else {
                node.title.as_str()
            };
            (node.id, title.to_owned(), arranged.contains(&node.id))
        })
        .collect();
    pages.sort_unstable_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::scale_tests::linked_graph;

    #[test]
    fn a_large_map_rebuilds_its_page_list_only_while_it_is_listed() {
        let mut graph = linked_graph(EAGER_PAGES + 1, 1);
        let mut list = PageList::default();
        let first = list.refresh(Some(&graph), HashSet::new(), false);
        assert_eq!(first.len(), EAGER_PAGES + 1);
        kernel::graph::apply::add_node(
            &mut graph,
            None,
            "https://later.example/".into(),
            kernel::geometry::PortablePoint::zero(),
        );
        let closed = list.refresh(Some(&graph), HashSet::new(), false);
        assert!(Rc::ptr_eq(&first, &closed));
        let open = list.refresh(Some(&graph), HashSet::new(), true);
        assert_eq!(open.len(), EAGER_PAGES + 2);
        assert!(Rc::ptr_eq(
            &open,
            &list.refresh(Some(&graph), HashSet::new(), true)
        ));
    }

    #[test]
    fn a_small_map_is_current_with_its_menu_closed() {
        let mut graph = linked_graph(3, 1);
        let mut list = PageList::default();
        assert_eq!(list.refresh(Some(&graph), HashSet::new(), false).len(), 3);
        let added = kernel::graph::apply::add_node(
            &mut graph,
            None,
            "https://a.example/".into(),
            kernel::geometry::PortablePoint::zero(),
        );
        let id = graph.get_node(added).unwrap().id;
        let pages = list.refresh(Some(&graph), HashSet::from([id]), false);
        assert_eq!(pages.first(), Some(&(id, "https://a.example/".into(), true)));
        assert!(list.refresh(None, HashSet::new(), false).is_empty());
    }
}
