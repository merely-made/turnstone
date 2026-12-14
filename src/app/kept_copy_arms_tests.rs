// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::{Action, Effect};

const PAGE: &str = "https://old.example/notes";

fn copy(version: &str, text: &str) -> KeptCopy {
    KeptCopy {
        address: PAGE.into(),
        title: Some("Old notes".into()),
        version: version.into(),
        text: text.into(),
        domain: "notes".into(),
    }
}

fn open(app: &mut App, address: &str) -> (uuid::Uuid, Vec<Effect>) {
    let effects = app.update(Action::OpenAddress(address.into()));
    (app.graph_runtimes.focused_member().unwrap(), effects)
}

fn fetches(effects: &[Effect]) -> bool {
    effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::FetchPage { .. } | Effect::FetchFavicon { .. } | Effect::FetchFeed { .. }
        )
    })
}

#[test]
fn a_kept_copy_opens_at_its_own_address_in_a_tile_titled_for_the_page_and_fetches_nothing() {
    let mut app = App::test_stub();
    let address = app.hold_kept_copy(copy("ab12", "kept words")).unwrap();
    let (node, effects) = open(&mut app, &address);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SpawnContent { node: spawned, url } if *spawned == node && *url == address
    )));
    assert!(!fetches(&effects), "{effects:?}");
    let pane = app.default_graph_pane();
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(node));
    let graph = app.graph_for_pane(pane).unwrap();
    let canvas = app.graph_runtimes.canvas(graph).unwrap();
    let (_, shown) = canvas.graph().get_node_by_url(&address).unwrap();
    assert_eq!(shown.id, node);
    assert_eq!(shown.title, "Old notes");
    assert!(
        canvas.graph().get_node_by_url(PAGE).is_none(),
        "the live page has no node of its own"
    );
}

#[test]
fn opening_the_same_page_version_twice_focuses_the_tile_that_shows_it() {
    let mut app = App::test_stub();
    let address = app.hold_kept_copy(copy("ab12", "kept words")).unwrap();
    let (first, _) = open(&mut app, &address);
    let pane = app.default_graph_pane();
    assert_eq!(app.workbench_for_pane(pane).unwrap().tile_count(), 1);
    // Another page takes focus, then the same copy is opened again.
    let other = app.update(Action::OpenAddress("mere://other".into()));
    assert!(!other.is_empty());
    app.update(Action::OpenInWorkbench);
    assert_ne!(app.graph_runtimes.focused_member(), Some(first));
    assert_eq!(app.workbench_for_pane(pane).unwrap().tile_count(), 2);
    let again = app.hold_kept_copy(copy("ab12", "kept words")).unwrap();
    assert_eq!(again, address);
    let (second, effects) = open(&mut app, &again);
    assert_eq!(second, first);
    assert_eq!(app.workbench_for_pane(pane).unwrap().tile_count(), 2);
    assert!(!fetches(&effects));
    // Another version is another copy and another tile.
    let newer = app.hold_kept_copy(copy("cd34", "newer words")).unwrap();
    let (third, _) = open(&mut app, &newer);
    assert_ne!(third, first);
    assert_eq!(app.workbench_for_pane(pane).unwrap().tile_count(), 3);
}

#[test]
fn a_copy_that_is_not_held_still_opens_its_node_and_leaves_the_line_to_the_reader() {
    // After a restart the node is restored at its address with nothing held.
    let mut app = App::test_stub();
    let address = crate::kept_copies::address(PAGE, "ab12", "notes").unwrap();
    assert!(app.kept_copies.get(&address).is_none());
    let (node, effects) = open(&mut app, &address);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::SpawnContent { node: spawned, .. } if *spawned == node
    )));
    assert!(!fetches(&effects));
}

#[test]
fn a_malformed_kept_copy_address_opens_nothing() {
    let mut app = App::test_stub();
    let effects = app.update(Action::OpenAddress("mere://kept-copy/ab12?other=1".into()));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::SpawnContent { .. }))
    );
    let mut broken = copy("ab12", "words");
    broken.version = "not valid!".into();
    assert!(app.hold_kept_copy(broken).is_err());
}
