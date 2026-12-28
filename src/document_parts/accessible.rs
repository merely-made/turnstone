use super::*;
#[cfg(not(target_arch = "wasm32"))]
use accesskit::{Node, NodeId, Role};
#[cfg(not(target_arch = "wasm32"))]
use uxtree::{UxTree, node_id_for_path, stitch};

fn roster_id(path: &str) -> Uuid {
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&blake3::hash(path.as_bytes()).as_bytes()[..16]);
    Uuid::from_bytes(bytes)
}
impl View {
    fn actions(&self, pane: PaneId) -> Vec<(String, String, Hit)> {
        let mut actions = self
            .buttons
            .iter()
            .map(|(_, hit)| {
                let label = match hit {
                    Hit::Open(_) => "Expand document parts",
                    Hit::Command(_, cmd) => cmd,
                    _ => "",
                };
                (label.to_string(), hit.clone())
            })
            .collect::<Vec<_>>();
        for member in self.visible.iter().filter(|_| self.selection_reader.is_none()) {
            if let Some(map) = self.maps.get(member) {
                for row in &map.rows {
                    let role = map.part(&row.target).map_or("part", |p| p.kind.as_str());
                    actions.push((
                        format!("{role}: {}", row.label),
                        Hit::Item(*member, map.offer(row)),
                    ));
                }
            }
        }
        let layouts = self
            .visible
            .iter()
            .filter_map(|id| {
                self.maps
                    .get(id)
                    .map(|m| (*id, m.generation, m.offset, m.page_size))
            })
            .collect::<Vec<_>>();
        let context = blake3::hash(
            format!(
                "{:?}/{:?}/{:?}/{:?}/{:?}/{:?}/{}/{:?}/{:?}/{}",
                self.current,
                self.ordered,
                self.input,
                self.following,
                self.this_use,
                self.extend,
                self.generation,
                self.active,
                layouts,
                self.toolbar
            )
            .as_bytes(),
        );
        actions
            .into_iter()
            .map(|(label, hit)| {
                let key = format!("{hit:?}/{context}");
                let id = blake3::hash(key.as_bytes()).to_hex();
                (format!("turnstone/map/{}/parts/{id}", pane.0), label, hit)
            })
            .collect()
    }
}
impl Views {
    pub fn roster(
        &self,
        pane: PaneId,
        selection: &mut std::borrow::Cow<'_, [Uuid]>,
    ) -> Vec<incipit::roster::RosterRow> {
        let Some(v) = self.panes.get(&pane) else {
            return vec![];
        };
        let mut parts = vec![];
        for (path, title, hit) in v.actions(pane) {
            let Hit::Item(member, offer) = hit else {
                continue;
            };
            let id = roster_id(&path);
            if v.maps[&member].selected.iter().any(|t| {
                t.part == offer.target.part
                    && (t.inclusion.is_empty() || t.inclusion == offer.place.path)
            }) {
                selection.to_mut().push(id);
            }
            parts.push(incipit::roster::RosterRow {
                member: id,
                title,
                url: offer.target.edition.resource,
                content_type: None,
                section_header: parts.is_empty().then_some("Document parts"),
            });
        }
        parts
    }
    pub fn choose(&mut self, id: Uuid) -> bool {
        for (&pane, v) in &mut self.panes {
            if let Some((_, _, hit)) = v
                .actions(pane)
                .into_iter()
                .find(|(path, _, hit)| matches!(hit, Hit::Item(..)) && roster_id(path) == id)
            {
                v.activate(hit);
                return true;
            }
        }
        false
    }
    pub fn commands(&self, pane: PaneId) -> Vec<(String, String)> {
        self.panes
            .get(&pane)
            .map(|v| {
                v.actions(pane)
                    .into_iter()
                    .map(|(id, label, _)| (id, label))
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn perform(&mut self, pane: PaneId, path: &str) -> bool {
        let Some(view) = self.panes.get_mut(&pane) else {
            return false;
        };
        let Some((_, _, hit)) = view
            .actions(pane)
            .into_iter()
            .find(|(key, _, _)| key == path)
        else {
            return false;
        };
        view.activate(hit);
        true
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl Views {
    pub(crate) fn trees(&self, pane: PaneId) -> Vec<UxTree> {
        let Some(v) = self.panes.get(&pane) else {
            return vec![];
        };
        v.actions(pane)
            .into_iter()
            .map(|(path, label, _)| {
                let mut n = Node::new(Role::Button);
                n.set_label(label);
                n.add_action(accesskit::Action::Click);
                stitch(&path, n, vec![])
            })
            .chain((!v.status.is_empty()).then(|| {
                let mut status = Node::new(Role::Status);
                status.set_label(v.status.clone());
                stitch(
                    &format!("turnstone/map/{}/parts/status", pane.0),
                    status,
                    vec![],
                )
            }))
            .collect()
    }
    pub(crate) fn routes(&self, tree: &UxTree, routes: &mut crate::a11y::ActionEnvelopes) {
        for (&pane, v) in &self.panes {
            for (path, _, _) in v.actions(pane) {
                let id = node_id_for_path(&path);
                if tree.nodes.iter().any(|(key, _)| *key == id) {
                    routes.insert(
                        id,
                        crate::a11y::action_envelope(
                            tree.root,
                            id,
                            crate::a11y::A11yRoute::DocumentPart { pane, id },
                        ),
                    );
                }
            }
        }
    }
    pub(crate) fn invoke(&mut self, pane: PaneId, id: NodeId) -> bool {
        let Some(v) = self.panes.get_mut(&pane) else {
            return false;
        };
        if let Some((_, _, hit)) = v
            .actions(pane)
            .into_iter()
            .find(|(path, _, _)| node_id_for_path(path) == id)
        {
            v.activate(hit);
            true
        } else {
            false
        }
    }
}
