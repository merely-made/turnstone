use super::*;

pub(super) fn project_chrome(app: &App) -> UxTree {
    let mut nodes = Vec::new();
    let mut children = Vec::new();
    for (path, label, _) in toolbar_actions(app) {
        let id = node_id_for_path(&path);
        let mut node = Node::new(Role::Button);
        node.set_label(label);
        node.add_action(accesskit::Action::Click);
        nodes.push((id, node));
        children.push(id);
    }
    if app.omnibar.open {
        let id = node_id_for_path("turnstone/chrome/omnibar");
        let mut n = Node::new(if app.omnibar.sensitive() {
            Role::PasswordInput
        } else {
            Role::TextInput
        });
        let label = match &app.omnibar.mode {
            crate::ui::OmnibarMode::MicronForm(prompt) => match prompt.stage {
                crate::ui::MicronFormStage::Field(index) => prompt
                    .form
                    .fields()
                    .get(index)
                    .map(|f| f.name())
                    .unwrap_or("Micron form"),
                crate::ui::MicronFormStage::Action => "Micron submit action",
                crate::ui::MicronFormStage::Confirm => "Micron submission confirmation",
            },
            crate::ui::OmnibarMode::Collections { .. } => "Collection name",
            #[cfg(feature = "authoring")]
            crate::ui::OmnibarMode::ClipDestination { .. } => "Choose a note for this clip",
            _ if app.omnibar.context.is_some() => "Search commands",
            _ => "omnibar",
        };
        n.set_label(label);
        n.set_author_id(OMNIBAR_KEY);
        n.add_action(accesskit::Action::Focus);
        n.set_value(app.omnibar.shown().text());
        nodes.push((id, n));
        children.push(id);
        for (index, suggestion) in app.omnibar.suggestions.iter().enumerate() {
            if matches!(
                suggestion,
                crate::ui::Suggestion::Prompt(_) | crate::ui::Suggestion::Hint(_)
            ) {
                let id = node_id_for_path(&format!("turnstone/chrome/prompt/{index}"));
                let mut prompt = Node::new(Role::Status);
                prompt.set_label(crate::chrome_view::row_text(suggestion));
                nodes.push((id, prompt));
                children.push(id);
            }
        }
        for (path, node, _) in omnibar_rows(app) {
            let id = node_id_for_path(&path);
            nodes.push((id, node));
            children.push(id);
        }
        if let Some(review) = app
            .omnibar
            .suggestions
            .iter()
            .find(|suggestion| crate::chrome_view::is_install_review(suggestion))
        {
            let id = node_id_for_path("turnstone/chrome/install-review");
            let mut n = Node::new(Role::Button);
            n.set_label(crate::chrome_view::row_text(review));
            nodes.push((id, n));
            children.push(id);
        }
    }
    if app.history_page.open {
        let base = "turnstone/chrome/history-page";
        let cfg = app.effective_history_config();
        let model = &app.history_page.model;
        let mut hp_children = Vec::new();
        if !cfg.all_sections_off() {
            for (suffix, label) in [("scope-all", "All sessions"), ("scope-this", "This session")] {
                let id = node_id_for_path(&format!("{base}/{suffix}"));
                let mut btn = Node::new(Role::Button);
                btn.set_label(label);
                nodes.push((id, btn));
                hp_children.push(id);
            }
            if let Some(notice) = model.unreadable_notice() {
                let id = node_id_for_path(&format!("{base}/unreadable"));
                let mut st = Node::new(Role::Status);
                st.set_label(notice);
                nodes.push((id, st));
                hp_children.push(id);
            }
            if cfg.last_trail
                && let Some(trail) = &model.last_trail
            {
                let mut items = Vec::new();
                for (i, entry) in trail.visit_order.iter().enumerate() {
                    let id = node_id_for_path(&format!("{base}/trail/{i}"));
                    let mut item = Node::new(Role::ListItem);
                    item.set_label(entry.accessible_label());
                    nodes.push((id, item));
                    items.push(id);
                }
                let list_id = node_id_for_path(&format!("{base}/trail"));
                let mut list = Node::new(Role::List);
                list.set_label("Last trail");
                list.set_children(items);
                nodes.push((list_id, list));
                hp_children.push(list_id);
            }
            if cfg.unfinished {
                let mut items = Vec::new();
                for (i, row) in model.unfinished.iter().enumerate() {
                    let id = node_id_for_path(&format!("{base}/unfinished/{i}"));
                    let mut item = Node::new(Role::ListItem);
                    item.set_label(format!("{} ({}%)", row.title, row.percent));
                    nodes.push((id, item));
                    items.push(id);
                }
                let list_id = node_id_for_path(&format!("{base}/unfinished"));
                let mut list = Node::new(Role::List);
                list.set_label("Unfinished");
                list.set_children(items);
                nodes.push((list_id, list));
                hp_children.push(list_id);
            }
            if cfg.keep_coming_back {
                let mut items = Vec::new();
                for (i, row) in model.keep_coming_back.iter().enumerate() {
                    let id = node_id_for_path(&format!("{base}/recurring/{i}"));
                    let mut item = Node::new(Role::ListItem);
                    item.set_label(format!("{} ({})", row.title, row.site));
                    nodes.push((id, item));
                    items.push(id);
                }
                let list_id = node_id_for_path(&format!("{base}/recurring"));
                let mut list = Node::new(Role::List);
                list.set_label("Keep coming back to");
                list.set_children(items);
                nodes.push((list_id, list));
                hp_children.push(list_id);
            }
        }
        let region_id = node_id_for_path(base);
        let mut region = Node::new(Role::Region);
        region.set_label("History page");
        region.set_children(hp_children);
        nodes.push((region_id, region));
        children.push(region_id);
    }
    if app.document_find.open {
        let input_id = node_id_for_path("turnstone/chrome/document-find/input");
        let mut input = Node::new(Role::SearchInput);
        input.set_label("Find in page");
        input.set_value(app.document_find.query());
        nodes.push((input_id, input));
        children.push(input_id);

        let status_id = node_id_for_path("turnstone/chrome/document-find/status");
        let mut status = Node::new(Role::Status);
        status.set_label(app.document_find.status());
        nodes.push((status_id, status));
        children.push(status_id);
    }
    if let Some(decision) = app.user_agent_decision.active() {
        let base = "turnstone/chrome/user-agent-decision";
        let mut decision_children = Vec::new();
        match decision {
            crate::user_agent_decision::PendingUserAgentDecision::Permission { .. } => {
                for (suffix, label) in [
                    ("allow-once", "Allow once"),
                    ("always-allow", "Always allow"),
                    ("deny", "Deny"),
                ] {
                    let id = node_id_for_path(&format!("{base}/{suffix}"));
                    let mut button = Node::new(Role::Button);
                    button.set_label(label);
                    nodes.push((id, button));
                    decision_children.push(id);
                }
            },
            crate::user_agent_decision::PendingUserAgentDecision::Authentication { .. } => {
                let username_id = node_id_for_path(&format!("{base}/username"));
                let mut username = Node::new(Role::TextInput);
                username.set_label("Username");
                username.set_description("credential value withheld from observation");
                nodes.push((username_id, username));
                decision_children.push(username_id);

                let password_id = node_id_for_path(&format!("{base}/password"));
                let mut password = Node::new(Role::PasswordInput);
                password.set_label("Password");
                password.set_description("credential value withheld from observation");
                nodes.push((password_id, password));
                decision_children.push(password_id);

                let remember_id = node_id_for_path(&format!("{base}/remember"));
                let mut remember = Node::new(Role::CheckBox);
                remember.set_label(
                    if app.user_agent_decision.authentication.remember_for_process {
                        "Remember until Turnstone closes, on"
                    } else {
                        "Remember until Turnstone closes, off"
                    },
                );
                nodes.push((remember_id, remember));
                decision_children.push(remember_id);

                for (suffix, label) in [("sign-in", "Sign in"), ("cancel", "Cancel")] {
                    let id = node_id_for_path(&format!("{base}/{suffix}"));
                    let mut button = Node::new(Role::Button);
                    button.set_label(label);
                    nodes.push((id, button));
                    decision_children.push(id);
                }
            },
        }
        if let Some(error) = &app.user_agent_decision.error {
            let error_id = node_id_for_path(&format!("{base}/error"));
            let mut status = Node::new(Role::Status);
            status.set_label(error.clone());
            nodes.push((error_id, status));
            decision_children.push(error_id);
        }
        let id = node_id_for_path(base);
        let mut dialog = Node::new(Role::Dialog);
        dialog.set_label(decision.prompt());
        dialog.set_description(format!(
            "request {} of {}",
            1,
            app.user_agent_decision.len()
        ));
        dialog.set_children(decision_children);
        nodes.push((id, dialog));
        children.push(id);
    }
    if app.shell_chrome_config().projects_shellbar()
        && let Some(caption) = crate::app::navigation_caption(app)
    {
        let id = node_id_for_path("turnstone/chrome/caption");
        let mut n = Node::new(Role::Label);
        n.set_label(caption);
        nodes.push((id, n));
        children.push(id);
    }
    let root_id = node_id_for_path("turnstone/chrome");
    let mut root = Node::new(Role::Group);
    root.set_label("chrome");
    root.set_children(children);
    nodes.push((root_id, root));
    UxTree {
        root: root_id,
        nodes,
    }
}
