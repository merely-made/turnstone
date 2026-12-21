use cartography::canvas::Canvas;
use incipit::roster::{SubgraphRowInput, build_subgraph_rows};
use mere_view::subgraph::{SUBGRAPHS_FILE, SessionSubgraphs};
use std::{cell::RefCell, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SubgraphRow {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) count: Option<usize>,
}

pub(crate) struct SubgraphIndex(RefCell<Result<Index, String>>);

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
    fn from_sessions(sessions: Result<SessionSubgraphs, String>) -> Self {
        Self(RefCell::new(sessions.map(|sessions| Index {
            sessions,
            revision: None,
            rows: Vec::new(),
        })))
    }

    pub(crate) fn open(dir: &Path) -> Self {
        let read = match std::fs::read(dir.join(SUBGRAPHS_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => Err(e.to_string()),
        };
        Self::from_sessions(read)
    }

    pub(super) fn rows(&self, canvas: &Canvas) -> Vec<SubgraphRow> {
        let mut rows = canvas
            .fold_records()
            .iter()
            .map(|record| SubgraphRow {
                name: record
                    .label
                    .clone()
                    .unwrap_or_else(|| record.id.to_string()),
                source: "Selection fold".into(),
                count: Some(record.members.len()),
            })
            .collect::<Vec<_>>();
        match &mut *self.0.borrow_mut() {
            Err(error) => rows.push(SubgraphRow {
                name: "Subgraphs unavailable".into(),
                source: error.clone(),
                count: None,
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
                }
            }));
        self.revision = Some(graph.revision());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_index_is_not_a_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SUBGRAPHS_FILE);
        std::fs::write(&path, b"broken").unwrap();
        let canvas = Canvas::new();
        assert_eq!(SubgraphIndex::open(dir.path()).rows(&canvas)[0].count, None);
        assert_eq!(SubgraphIndex::default().rows(&canvas)[0].count, Some(0));
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
    }
}
