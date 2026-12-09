// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::ask::AskAnchor;

fn ask_path(anchor: AskAnchor) -> String {
    match anchor {
        AskAnchor::Tile(member) => format!("turnstone/ask/tile/{member}"),
        AskAnchor::Window(window) => format!("turnstone/ask/window/{window}"),
    }
}

/// The line of the Ask that holds the keys, when its kind takes one.
pub(super) fn ask_line_focus(app: &App) -> Option<NodeId> {
    let ask = app.asks.focused()?;
    let base = ask_path(ask.anchor);
    if let Some(decision) = ask.kind.decision() {
        return decision.accepts_text().then(|| {
            node_id_for_path(&format!(
                "{base}/field/{}",
                field_name(decision.authentication.field)
            ))
        });
    }
    ask.kind
        .takes_line()
        .then(|| node_id_for_path(&format!("{base}/line")))
}

fn field_name(field: crate::user_agent_decision::AuthenticationField) -> &'static str {
    match field {
        crate::user_agent_decision::AuthenticationField::Username => "username",
        crate::user_agent_decision::AuthenticationField::Password => "password",
    }
}

/// A web decision's fields and buttons. A credential's value is never
/// projected, only that the field exists and whether it holds the keys.
fn project_decision(
    base: &str,
    band: &crate::ask::AskBand,
    nodes: &mut Vec<(NodeId, Node)>,
    group_children: &mut Vec<NodeId>,
) {
    for field in &band.fields {
        let id = node_id_for_path(&format!("{base}/field/{}", field_name(field.field)));
        let mut input = Node::new(match field.field {
            crate::user_agent_decision::AuthenticationField::Username => Role::TextInput,
            crate::user_agent_decision::AuthenticationField::Password => Role::PasswordInput,
        });
        input.set_label(field.label);
        input.set_description("credential value withheld from observation");
        input.add_action(accesskit::Action::Focus);
        nodes.push((id, input));
        group_children.push(id);
    }
    for button in &band.buttons {
        let suffix = match button.control {
            crate::ask::DecisionControl::Choice(choice) => format!("{choice:?}").to_lowercase(),
            crate::ask::DecisionControl::Remember => "remember".into(),
            crate::ask::DecisionControl::SignIn => "sign-in".into(),
            crate::ask::DecisionControl::Cancel => "cancel".into(),
            crate::ask::DecisionControl::Field(_) => continue,
        };
        let id = node_id_for_path(&format!("{base}/{suffix}"));
        let remember = button.control == crate::ask::DecisionControl::Remember;
        let mut node = Node::new(if remember {
            Role::CheckBox
        } else {
            Role::Button
        });
        node.set_label(if remember {
            button.label.replace("Remember until close", "Remember until Turnstone closes")
        } else {
            button.label.clone()
        });
        if button.enabled {
            node.add_action(accesskit::Action::Click);
        }
        nodes.push((id, node));
        group_children.push(id);
    }
}

/// Every anchor's visible Ask as a group: its prompt rows, its line as the
/// band shows it (bullets for a hidden line), its refusal, and its place in
/// the queue. Read from the same projection the band paints.
pub(super) fn project_asks(app: &App, nodes: &mut Vec<(NodeId, Node)>, children: &mut Vec<NodeId>) {
    for anchor in app.asks.anchors() {
        let Some(band) = app.asks.band(anchor) else {
            continue;
        };
        let base = ask_path(anchor);
        let heading = band.lines.first().cloned().unwrap_or_default();
        let mut group_children = Vec::new();
        for (row, text) in band.lines.iter().enumerate().skip(1) {
            let id = node_id_for_path(&format!("{base}/row/{row}"));
            let mut status = Node::new(Role::Status);
            status.set_label(text.clone());
            nodes.push((id, status));
            group_children.push(id);
        }
        if let Some(line) = &band.line {
            let masked = app.asks.active(anchor).is_some_and(|ask| ask.kind.masked());
            let id = node_id_for_path(&format!("{base}/line"));
            let mut input = Node::new(if masked {
                Role::PasswordInput
            } else {
                Role::TextInput
            });
            input.set_label(heading.clone());
            input.set_value(line.clone());
            input.add_action(accesskit::Action::Focus);
            nodes.push((id, input));
            group_children.push(id);
        }
        project_decision(&base, &band, nodes, &mut group_children);
        if let Some(error) = &band.error {
            let id = node_id_for_path(&format!("{base}/error"));
            let mut status = Node::new(Role::Status);
            status.set_label(error.clone());
            nodes.push((id, status));
            group_children.push(id);
        }
        let id = node_id_for_path(&base);
        let mut group = Node::new(if band.request.is_some() {
            Role::Dialog
        } else {
            Role::Group
        });
        group.set_label(heading);
        if let Some(count) = &band.count {
            group.set_description(count.clone());
        }
        group.set_children(group_children);
        nodes.push((id, group));
        children.push(id);
    }
}
