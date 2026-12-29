use std::io::Write;

use accesskit::{Node, NodeId, TreeId, TreeUpdate};
use serde_json::{Value, json};
use uxtree::envelope::{AddressSpace, Envelope, Stability, TreeAddress};
use uxtree::lint::ADVERTISED_ACTIONS;

use super::{PrimaryA11yFrame, Shell};
use crate::a11y::{ActionEnvelope, ActionEnvelopes};

type Observation = Envelope<AddressSpace<NodeId>, (), ()>;

/// The producer supplies identity even for a heading or a container. Keep
/// these observations out of the action admission and generation tables.
#[derive(Default)]
pub(super) struct HostObservations(std::collections::HashMap<NodeId, Observation>);

impl HostObservations {
    pub(super) fn collect_from(&mut self, tree: &uxtree::UxTree) {
        self.0 = tree
            .derived_envelopes(AddressSpace::Producer(tree.root))
            .map(|envelope| (envelope.address.local, envelope))
            .collect();
    }

    pub(super) fn get(&self, (tree, id): TreeAddress) -> Option<&Observation> {
        if tree != TreeId::ROOT {
            return None;
        }
        self.0.get(&id)
    }
}

impl Shell {
    pub(super) fn observed_primary_a11y(&mut self) -> (PrimaryA11yFrame, HostObservations) {
        self.sync_content_placements();
        self.drain_surface_accessibility();
        let plan = self.surface_plan();
        let mut observations = HostObservations::default();
        let frame = self.primary_a11y_frame(None, &plan, Some(&mut observations));
        (frame, observations)
    }

    pub(in crate::shell) fn record_uxtree(
        &mut self,
        name: &str,
        public_fixture: bool,
    ) -> Result<(), String> {
        let (frame, observations) = self.observed_primary_a11y();
        let PrimaryA11yFrame {
            update,
            visible,
            guests,
            routes,
            ..
        } = frame;
        let forest = self
            .surface_a11y
            .tooling_forest(update, &visible, &guests)?;
        let snapshot = tooling_snapshot(&forest, &observations, &routes, public_fixture);
        let path = self.shared_out_dir.join(format!("{name}.uxtree.json"));
        let bytes = serde_json::to_vec_pretty(&snapshot).map_err(|error| error.to_string())?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                format!("record-uxtree could not create {}: {error}", path.display())
            })?;
        file.write_all(&bytes).map_err(|error| error.to_string())
    }
}

fn tooling_snapshot(
    forest: &[TreeUpdate],
    observations: &HostObservations,
    routes: &ActionEnvelopes,
    public_fixture: bool,
) -> Value {
    let protected = crate::a11y::protected_addresses(forest);
    let trees: Vec<_> = forest
        .iter()
        .map(|tree| {
            let nodes: Vec<_> = tree
                .nodes
                .iter()
                .map(|(id, node)| {
                    let text_allowed = public_fixture && !protected.contains(&(tree.tree_id, *id));
                    let text = text_allowed.then(|| node_text(node));
                    let envelope = observations.get((tree.tree_id, *id)).map(|observation| {
                        observed_envelope(observation, routes.get(id), text_allowed)
                    });
                    let actions: Vec<_> = ADVERTISED_ACTIONS
                        .iter()
                        .filter(|action| node.supports_action(**action))
                        .map(|action| format!("{action:?}"))
                        .collect();
                    json!({
                        "node_id": id.0.to_string(),
                        "role": format!("{:?}", node.role()),
                        "children": node.children().iter().map(|id| id.0.to_string()).collect::<Vec<_>>(),
                        "graft_tree_id": node.tree_id().map(|id| id.0),
                        "bounds": node.bounds().map(|r| [r.x0, r.y0, r.x1, r.y1]),
                        "transform": node.transform().map(|t| t.as_coeffs()),
                        "actions": actions,
                        "text_redacted": !text_allowed,
                        "text": text,
                        "envelope": envelope,
                    })
                })
                .collect();
            json!({
                "tree_id": tree.tree_id.0,
                "root_node_id": tree.tree.as_ref().map(|tree| tree.root.0.to_string()),
                "focus_node_id": tree.focus.0.to_string(),
                "nodes": nodes,
            })
        })
        .collect();
    json!({
        "kind": "turnstone-uxtree-snapshot",
        "root_tree_id": TreeId::ROOT.0,
        "public_fixture_text": public_fixture,
        "trees": trees,
    })
}

fn node_text(node: &Node) -> Value {
    #[cfg(test)]
    TEXT_READS.with(|reads| reads.set(reads.get() + 1));
    json!({"label": node.label(), "value": node.value(), "description": node.description()})
}

#[cfg(test)]
thread_local! {
    static TEXT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn observed_envelope(
    envelope: &Observation,
    route: Option<&ActionEnvelope>,
    text_allowed: bool,
) -> Value {
    let route = route.filter(|action| action.address == envelope.address);
    let address = match envelope.address.instance {
        AddressSpace::Producer(NodeId(instance)) => json!({"producer": instance.to_string()}),
        AddressSpace::Grafted(tree) => json!({"tree_id": tree.0}),
    };
    let stability = match route.map_or(envelope.stability, |action| action.stability) {
        Stability::Life => json!({"kind": "life"}),
        Stability::Scoped { revision } => json!({"kind": "scoped", "revision": revision}),
        Stability::Derived { generation } => json!({"kind": "derived", "generation": generation}),
        Stability::Authored => json!({"kind": "authored"}),
    };
    let (action_ids, domain_ref, authored_key) = if text_allowed {
        (
            Some(route.map_or(&[][..], |action| action.action_ids.as_slice())),
            route.and_then(|action| action.domain_ref),
            route.and_then(|action| action.authored_key.as_deref()),
        )
    } else {
        (None, None, None)
    };
    json!({
        "address": {"instance": address, "node_id": envelope.address.local.0.to_string()},
        "stability": stability,
        "provenance": "turnstone",
        "action_ids": action_ids,
        "domain_ref": domain_ref,
        "authored_key": authored_key,
    })
}

#[cfg(test)]
#[path = "shell_uxtree_snapshot_tests.rs"]
mod tests;
