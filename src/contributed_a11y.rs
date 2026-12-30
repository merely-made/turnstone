use std::collections::HashMap;

use accesskit::{NodeId, Role, TreeUpdate};
use genet_scripted_dom::NodeId as DomNodeId;
use uxtree::envelope::TreeAddress;
use uxtree::{UxTree, node_id_for_path};

use crate::contributed_surface::ContributedSurfaceSessions;
use crate::panes::{PaneId, PaneSpec};
use crate::surface::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContributedA11yRoute {
    pub pane: PaneId,
    pub generation: u64,
    pub node: DomNodeId,
}

pub(crate) fn apply_route(
    sessions: &mut ContributedSurfaceSessions,
    current_spec: Option<&PaneSpec>,
    route: ContributedA11yRoute,
    action: accesskit::Action,
    data: Option<accesskit::ActionData>,
) -> bool {
    let Some(spec) = current_spec.filter(|spec| spec.id == route.pane) else {
        return false;
    };
    let Some(surface) = sessions.get_mut(route.pane) else {
        return false;
    };
    if surface.generation() != route.generation || !surface.matches(&spec.kind, &spec.source) {
        return false;
    }
    surface
        .accessibility_action(action, route.node, data)
        .is_some()
}

#[derive(Clone, Debug)]
pub(crate) struct PublishedRoute {
    pub address: TreeAddress,
    pub route: ContributedA11yRoute,
    pub rect: Rect,
    pub source: std::sync::Arc<TreeUpdate>,
}

impl PartialEq for PublishedRoute {
    fn eq(&self, other: &Self) -> bool {
        self.address == other.address
            && self.route == other.route
            && self.rect == other.rect
            && source_trees_equal(&self.source, &other.source)
    }
}

pub(crate) fn source_trees_equal(
    left: &std::sync::Arc<TreeUpdate>,
    right: &std::sync::Arc<TreeUpdate>,
) -> bool {
    #[cfg(test)]
    SOURCE_COMPARISONS.with(|count| count.set(count.get() + 1));
    left.as_ref() == right.as_ref()
}

#[cfg(test)]
thread_local! {
    static SOURCE_COMPARISONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn count_source_comparisons(f: impl FnOnce()) -> usize {
    SOURCE_COMPARISONS.with(|count| count.set(0));
    f();
    SOURCE_COMPARISONS.with(std::cell::Cell::get)
}

pub(crate) struct ContributedA11yProjection {
    pub trees: HashMap<PaneId, UxTree>,
    pub guests: Vec<TreeUpdate>,
    pub routes: HashMap<TreeAddress, PublishedRoute>,
    pub focus: Option<NodeId>,
}

pub(crate) fn project(
    sessions: &ContributedSurfaceSessions,
    pane_rects: &HashMap<PaneId, Rect>,
    focused_pane: Option<PaneId>,
    mut observations: Option<&mut crate::a11y::Observations>,
) -> ContributedA11yProjection {
    let mut trees = HashMap::new();
    let mut guests = Vec::new();
    let mut routes = HashMap::new();
    let mut focus = None;
    let mut panes: Vec<_> = sessions.iter().collect();
    panes.sort_by_key(|(pane, _)| pane.0);
    for (pane, session) in panes {
        let Some(rect) = pane_rects.get(&pane).copied().filter(|r| {
            [r.x, r.y, r.w, r.h].into_iter().all(f32::is_finite) && r.w > 0.0 && r.h > 0.0
        }) else {
            continue;
        };
        let scope = namespace(pane, session.generation());
        let Some(local) = session.accessibility_tree_observing(|projection| {
            if let Some(observations) = observations.as_deref_mut() {
                observations.document(scope.tree_id, projection);
            }
        }) else {
            continue;
        };
        let source = std::sync::Arc::new(local.0.clone());
        let (tree, guest, pane_routes, pane_focus) = namespace_tree(
            scope,
            session.descriptor().label.as_str(),
            rect,
            local,
            focused_pane == Some(pane) && session.accessibility_focus().is_some(),
        );
        routes.extend(pane_routes.into_iter().map(|(id, route)| {
            let address = (guest.tree_id, id);
            (
                address,
                PublishedRoute {
                    address,
                    route,
                    rect,
                    source: source.clone(),
                },
            )
        }));
        trees.insert(pane, tree);
        guests.push(guest);
        focus = focus.or(pane_focus);
    }
    ContributedA11yProjection {
        trees,
        guests,
        routes,
        focus,
    }
}

struct Namespace {
    pane: PaneId,
    generation: u64,
    root: NodeId,
    tree_id: accesskit::TreeId,
}

fn namespace(pane: PaneId, generation: u64) -> Namespace {
    let path = format!("turnstone/contributed/{}/admission/{generation}", pane.0);
    Namespace {
        pane,
        generation,
        root: node_id_for_path(&path),
        tree_id: uxtree::graft::tree_id_for_path(&path),
    }
}

fn namespace_tree(
    scope: Namespace,
    label: &str,
    rect: Rect,
    (update, action_map): (TreeUpdate, HashMap<NodeId, DomNodeId>),
    carries_focus: bool,
) -> (
    UxTree,
    TreeUpdate,
    HashMap<NodeId, ContributedA11yRoute>,
    Option<NodeId>,
) {
    let Namespace {
        pane,
        generation,
        root,
        tree_id,
    } = scope;
    let mut graft = uxtree::graft::graft_node(
        Role::Group,
        tree_id,
        (rect.x as f64, rect.y as f64),
        (rect.w as f64, rect.h as f64),
    );
    graft.set_label(label);
    let mut guest = uxtree::graft::as_subtree(update, tree_id);
    if let Some(root) = guest.tree.as_ref().map(|tree| tree.root)
        && let Some((_, node)) = guest.nodes.iter_mut().find(|(id, _)| *id == root)
        && node.role() == Role::Window
    {
        node.set_role(Role::Group);
        // An embedded window fills its pane. Its origin is already on the
        // graft transform; only the local viewport belongs on this group.
        if node.bounds().is_none()
            && let Some(viewport) = graft.bounds()
        {
            node.set_bounds(viewport);
        }
    }
    let routes = action_map
        .into_iter()
        .map(|(id, node)| {
            (
                id,
                ContributedA11yRoute {
                    pane,
                    generation,
                    node,
                },
            )
        })
        .collect();
    (
        UxTree {
            root,
            nodes: vec![(root, graft)],
        },
        guest,
        routes,
        carries_focus.then_some(root),
    )
}

pub(crate) fn published_route_is_current(
    sessions: &ContributedSurfaceSessions,
    route: &PublishedRoute,
    current_rect: Option<Rect>,
    target: TreeAddress,
    action: accesskit::Action,
) -> bool {
    target == route.address
        && current_rect == Some(route.rect)
        && sessions.get(route.route.pane).is_some_and(|session| {
            session.generation() == route.route.generation
                && session
                    .accessibility_tree()
                    .is_some_and(|(source, actions)| {
                        source == *route.source
                            && actions.get(&target.1) == Some(&route.route.node)
                            && source.nodes.iter().any(|(id, n)| {
                                *id == target.1
                                    && !n.is_hidden()
                                    && !n.is_disabled()
                                    && n.supports_action(action)
                            })
                    })
        })
}

#[cfg(test)]
#[path = "contributed_a11y/tests.rs"]
mod tests;
