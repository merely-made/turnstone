use cartography::canvas::Canvas;
use incipit::collections::{Collection, CollectionIndex};
use incipit::roster::{SubgraphRowInput, build_subgraph_rows};
use kernel::graph::Graph;
use mere_view::subgraph::SessionSubgraphs;
use std::cell::{Ref, RefCell};

use crate::panes::roster::SubgraphRow;

pub struct SubgraphIndex {
    collections: RefCell<CollectionIndex>,
    sessions: RefCell<Result<Index, String>>,
}

struct Index {
    sessions: SessionSubgraphs,
    revision: Option<u64>,
    rows: Vec<SubgraphRow>,
}

impl Default for SubgraphIndex {
    fn default() -> Self {
        Self::from_sessions(Ok(SessionSubgraphs::new().with_default_session()))
    }
}

impl SubgraphIndex {
    pub(crate) fn from_sessions(sessions: Result<SessionSubgraphs, String>) -> Self {
        let sessions = sessions.map(|sessions| Index {
            sessions,
            revision: None,
            rows: Vec::new(),
        });
        Self {
            collections: RefCell::default(),
            sessions: RefCell::new(sessions),
        }
    }

    pub fn collections(&self, graph: &Graph) -> Ref<'_, [Collection]> {
        self.collections.borrow_mut().refresh(graph);
        Ref::map(self.collections.borrow(), CollectionIndex::listed)
    }

    pub fn rows(&self, canvas: &Canvas) -> Vec<SubgraphRow> {
        let collections = self.collections(canvas.graph());
        let mut rows = collections
            .iter()
            .map(|collection| SubgraphRow {
                name: collection.name.clone(),
                source: "Collection".into(),
                count: Some(collection.members),
                opens: Some((collection.id, collection.url.clone())),
            })
            .collect::<Vec<_>>();
        rows.extend(canvas.fold_records().iter().map(|record| {
            SubgraphRow {
                name: record
                    .label
                    .clone()
                    .unwrap_or_else(|| record.id.to_string()),
                source: "Selection fold".into(),
                count: Some(record.members.len()),
                opens: None,
            }
        }));
        match &mut *self.sessions.borrow_mut() {
            Err(error) => rows.push(SubgraphRow {
                name: "Subgraphs unavailable".into(),
                source: error.clone(),
                count: None,
                opens: None,
            }),
            Ok(index) => {
                index.refresh(canvas);
                rows.extend_from_slice(&index.rows);
            },
        }
        rows
    }
}

impl Index {
    fn refresh(&mut self, canvas: &Canvas) {
        let graph = canvas.graph();
        if self.revision == Some(graph.revision()) {
            return;
        }
        let ids: Vec<_> = self.sessions.subgraphs().iter().map(|g| g.id).collect();
        let mut inputs = Vec::with_capacity(ids.len());
        self.rows.clear();
        for id in ids {
            let delta = match self.sessions.try_reconcile(graph, id) {
                Ok(delta) => delta,
                Err(reason) => {
                    self.rows.push(SubgraphRow {
                        name: format!("Subgraph {id} unavailable"),
                        source: reason,
                        count: None,
                        opens: None,
                    });
                    continue;
                },
            };
            let Some(group) = self.sessions.get(id) else {
                continue;
            };
            inputs.push(SubgraphRowInput {
                id,
                kind: group.kind.clone(),
                binding: group.binding.clone(),
                member_count: group.anchors.len(),
                added_count: delta.as_ref().map_or(0, |d| d.added.len()),
                removed_count: delta.as_ref().map_or(0, |d| d.removed.len()),
                selected: false,
            });
        }
        self.rows
            .extend(build_subgraph_rows(inputs).into_iter().map(|row| {
                SubgraphRow {
                    name: format!("{} {}", row.kind_label, row.id),
                    source: [row.binding_label, row.selectors_label, row.drift_label]
                        .into_iter()
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                    count: Some(row.member_count),
                    opens: None,
                }
            }));
        self.revision = Some(graph.revision());
    }
}
