// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::{Action, Effect};
use crate::ask::AskAction;
#[test]
fn micron_host_editor_exposes_current_field_and_prompt_without_secrets() {
    let mut app = App::test_stub();
    let address = "7fc8950ec4e50695be76eddc8e539ee8:/page/index.mu";
    let source = "`[Submit`:/page/capture.mu`name|secret]\nName: `<name`seed>\nSecret: `<!|secret`mask-seed>\n";
    app.update(Action::OpenAddress(address.into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.content.note_fetched(
        member,
        address.into(),
        crate::content::FetchedDocument {
            bytes: source.as_bytes().to_vec(),
            content_type: None,
            body: source.into(),
            effective_url: Some(address.into()),
            http_response: None,
            acquired_at_ms: 1,
        },
        source.len(),
    );
    app.update(Action::ComposeFocusedMicronForm);
    let focus = host_input_focus(&app).expect("the active editor owns host focus");
    let line = |app: &App| app.asks.focused().map(|ask| ask.line.text().to_string());
    let text = line(&app);
    assert!(focus_host_input(&mut app, focus));
    assert_eq!(line(&app), text, "Focus does not reset or submit the form");
    let host = project_app(&app).to_tree_update(host_input_focus(&app));
    let mut publication = cambium_winit_a11y::guest::ForeignA11y::<uuid::Uuid>::new();
    let safe = publication.initial_host(host.clone(), &[]).unwrap();
    let consumer = accesskit_consumer::Tree::new(safe, true);
    assert!(
        consumer
            .state()
            .focus()
            .unwrap()
            .label()
            .is_some_and(|label| label.starts_with("name"))
    );
    assert!(
        host.nodes
            .iter()
            .find(|(id, _)| *id == focus)
            .unwrap()
            .1
            .supports_action(accesskit::Action::Focus)
    );
    publication.frame(host, &[]).unwrap();
    assert!(
        a11y_lines(&app)
            .iter()
            .any(|line| line.starts_with("textinput: name") && line.ends_with("= seed"))
    );
    assert!(
        a11y_lines(&app)
            .iter()
            .any(|line| line.contains("Enter to continue"))
    );
    app.update(Action::Ask(AskAction::Commit));
    let tree = project_app(&app);
    let host = tree.to_tree_update(host_input_focus(&app));
    let safe = publication.initial_host(host.clone(), &[]).unwrap();
    let consumer = accesskit_consumer::Tree::new(safe, true);
    let focused = consumer.state().focus().unwrap();
    assert!(
        focused
            .label()
            .is_some_and(|label| label.starts_with("secret"))
    );
    assert_eq!(focused.role(), Role::PasswordInput);
    assert_ne!(focused.value().as_deref(), Some("mask-seed"));
    publication.frame(host, &[]).unwrap();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.role() == Role::PasswordInput
                && n.label().is_some_and(|label| label.starts_with("secret")))
    );
    assert!(!a11y_lines(&app).join("\n").contains("mask-seed"));
    app.update(Action::Ask(AskAction::Commit));
    assert!(
        a11y_lines(&app)
            .iter()
            .any(|line| line.contains("type send and press Enter"))
    );
    app.update(Action::Ask(AskAction::Insert("send".into())));
    let effects = app.update(Action::Ask(AskAction::Commit));
    assert_eq!(
        effects
            .iter()
            .filter(|e| matches!(e, Effect::SubmitMicron { .. }))
            .count(),
        1
    );
}
