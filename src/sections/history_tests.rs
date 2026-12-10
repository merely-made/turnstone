// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The history sections of Overview (D47): Recent, This node and Removed,
//! which carry what the retired Trail pane listed.

use super::*;
use crate::action::Action;

#[test]
fn this_node_lists_the_focused_nodes_addresses_once_it_has_gone_somewhere() {
    let mut app = App::test_stub();
    assert!((THIS_NODE_SECTION.gather)(&app).is_empty(), "no node is focused");

    app.update(Action::OpenAddress("https://example.com/".into()));
    assert!(
        (THIS_NODE_SECTION.gather)(&app).is_empty(),
        "a node that has gone nowhere has no history to show"
    );

    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ContentNavigationCommitted {
        member,
        url: "https://www.iana.org/help/example-domains".into(),
    });
    let rows = (THIS_NODE_SECTION.gather)(&app);
    assert_eq!(
        rows.iter().map(|row| row.text.as_str()).collect::<Vec<_>>(),
        ["example.com/", "www.iana.org/help/example-domains"],
        "oldest first, scheme stripped"
    );
    assert_eq!(
        rows[0].activate,
        Some(SectionActivate::Open("https://example.com/".into())),
        "a row opens its address"
    );
}

#[test]
fn this_node_is_a_provider_overview_can_compose_beside_recent() {
    assert_eq!(by_id("this-node").map(|p| p.title), Some("This node"));
    let ids: Vec<_> = resolve(&["recent".into(), "this-node".into(), "removed".into()])
        .iter()
        .map(|p| p.title)
        .collect();
    assert_eq!(ids, ["Recent", "This node", "Removed"]);
}

#[test]
fn recent_rows_open_their_url() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/".into()));
    let rows = (RECENT_SECTION.gather)(&app);
    assert_eq!(rows[0].text, "example.com/");
    assert_eq!(
        rows[0].activate,
        Some(SectionActivate::Open("https://example.com/".into()))
    );
}

#[test]
fn removed_lists_closed_sessions_and_a_row_names_its_session() {
    let mut app = App::test_stub();
    let id = crate::panes::SessionId::new();
    let mut manifest = pandect::GraphSessionManifest::new(
        id,
        crate::panes::GraphId::from_uuid(uuid::Uuid::from_u128(0xb)),
    );
    manifest.display_name = Some("expedition".into());
    app.trash.push(manifest);

    let rows = (REMOVED_SECTION.gather)(&app);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].text, "Recover session expedition");
    assert_eq!(rows[0].activate, Some(SectionActivate::RecoverSession(id)));
}

#[test]
fn a_removed_session_row_reaches_the_shell_as_recover_session() {
    let mut app = App::test_stub();
    let id = crate::panes::SessionId::new();
    app.trash.push(pandect::GraphSessionManifest::new(
        id,
        crate::panes::GraphId::from_uuid(uuid::Uuid::from_u128(0xc)),
    ));
    let mut pane = crate::swatch_pane::SwatchPane::new(crate::swatch_pane::GLOSS_MINIMAP);
    pane.set_sections(vec![REMOVED_SECTION]);
    pane.sync(&app, 640.0, 480.0);
    let _ = pane.scene(640, 480, 1.0);
    let (x, y) = pane
        .resolve(
            &taproot::Selector::class("section-row").containing("Recover session"),
            [0.0, 0.0, 640.0, 480.0],
        )
        .expect("the removed session row is drawn");
    assert_eq!(
        pane.click(x, y, 640, 480),
        vec![crate::swatch_pane::SwatchIntent::Activate(
            crate::swatch_pane::SwatchActivate::RecoverSession(id)
        )]
    );
}
