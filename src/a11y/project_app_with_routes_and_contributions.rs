use super::*;

pub(crate) fn project_app_with_routes_and_contributions(
    app: &App,
    mut contributions: std::collections::HashMap<crate::panes::PaneId, UxTree>,
) -> (UxTree, ActionEnvelopes) {
    let mut orrery_pane = None;
    let mut tree = project_app_capturing(app, &mut orrery_pane, &mut |pane| {
        contributions.remove(&pane)
    });

    let mut routes = ActionEnvelopes::new();
    for (path, _, action) in toolbar_actions(app) {
        let id = node_id_for_path(&path);
        routes.insert(
            id,
            action_envelope(tree.root, id, A11yRoute::Action(action)),
        );
    }
    let id = node_id_for_path("turnstone/chrome/omnibar");
    routes.insert(id, action_envelope(tree.root, id, A11yRoute::OpenOmnibar));
    for (path, _, route) in omnibar_rows(app) {
        if let Some(route) = route {
            let id = node_id_for_path(&path);
            routes.insert(id, action_envelope(tree.root, id, route));
        }
    }
    let controls = history_page::history_nodes(app).map(|page| page.controls);
    for (index, (id, action)) in controls.into_iter().flatten().enumerate() {
        let route = A11yRoute::HistoryControl { index, action };
        routes.insert(id, action_envelope(tree.root, id, route));
    }
    if let Some(pane) = orrery_pane {
        for (_, node) in app.graph_runtimes.graph().nodes() {
            let id = node_id_for_path(&format!("turnstone/frozen-projection/instance/{}", node.id));
            let route = A11yRoute::SelectMember {
                pane,
                member: node.id,
            };
            routes.insert(id, action_envelope(tree.root, id, route));
        }
    }
    app.graph_views.parts.routes(&tree, &mut routes);
    add_window_captions(&mut tree, &mut routes, 0);
    (tree, routes)
}

pub(super) fn add_window_captions(tree: &mut UxTree, routes: &mut ActionEnvelopes, slot: usize) {
    use cambium_rootstock::WindowCommand;
    if cfg!(target_os = "macos") {
        return;
    }
    let labels = cambium_genet_winit_host::CaptionLabels::default();
    for (key, label, command) in [
        ("minimize", labels.minimize, WindowCommand::Minimize),
        ("maximize", labels.maximize, WindowCommand::ToggleMaximize),
        ("close", labels.close, WindowCommand::Close),
    ] {
        let id = node_id_for_path(&format!("turnstone/window/{slot}/{key}"));
        let mut button = Node::new(Role::Button);
        button.set_label(label);
        button.add_action(accesskit::Action::Click);
        if let Some((_, root)) = tree.nodes.iter_mut().find(|(id, _)| *id == tree.root) {
            root.push_child(id);
        }
        tree.nodes.push((id, button));
        routes.insert(
            id,
            action_envelope(tree.root, id, A11yRoute::WindowCaption(command)),
        );
    }
}
