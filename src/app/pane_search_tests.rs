// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use cambium::{
    STALE_SEARCH, SurfaceSearch, SurfaceSearchActivation, SurfaceSearchRow, SurfaceSearchRows,
};

use super::*;
use crate::panes::PaneId;

fn offer(revision: &str) -> SurfaceSearch {
    SurfaceSearch {
        revision: revision.into(),
        label: "Kept pages".into(),
        prompt: "Search kept pages".into(),
    }
}

fn rows(revision: &str, summary: &str) -> SurfaceSearchRows {
    SurfaceSearchRows {
        revision: revision.into(),
        rows: vec![SurfaceSearchRow {
            id: "kept-1".into(),
            title: "Old notes".into(),
            detail: Some("https://example.test/notes".into()),
        }],
        summary: summary.into(),
    }
}

/// An app whose focused resident graph pane has a record and offers `r1`.
fn app_with_offer() -> (App, PaneId) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://resident/notes".into()));
    let resident = app.active_pane.expect("resident graph pane");
    let record = crate::resident_graph::surface_record(
        crate::resident_graph::LABEL,
        "Resident graph: notes",
        &mere_view::ViewStatus::Ready,
        None,
        None,
    );
    assert!(app.publish_surface_record(resident, Some(record)));
    assert!(app.publish_surface_search(resident, Some(offer("r1"))));
    (app, resident)
}

/// The queries the effects carry: (ask, text, offered revision).
fn queries(effects: &[Effect]) -> Vec<(u64, String, String)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::SearchPane {
                ask, text, offer, ..
            } => Some((*ask, text.clone(), offer.search.revision.clone())),
            _ => None,
        })
        .collect()
}

fn lines(app: &App) -> Vec<String> {
    app.omnibar
        .suggestions
        .iter()
        .map(crate::observe::suggestion_line)
        .collect()
}

#[test]
fn the_row_is_offered_only_while_a_pane_offers_a_search() {
    let (mut app, resident) = app_with_offer();
    let row = |app: &App| {
        app.available_actions()
            .into_iter()
            .find(|(label, _)| label == "Search kept pages")
    };
    assert_eq!(row(&app).map(|(_, action)| action), Some(Action::SearchPane));
    app.publish_surface_search(resident, None);
    assert_eq!(row(&app), None, "no offer, no row");
    // Running it with nothing on offer opens nothing.
    app.update(Action::SearchPane);
    assert!(!app.omnibar.open);
}

#[test]
fn opening_sends_the_empty_query_and_typing_sends_each_text() {
    let (mut app, _) = app_with_offer();
    let opened = app.update(Action::SearchPane);
    assert!(app.omnibar.open && app.omnibar.mode == OmnibarMode::PaneSearch);
    assert_eq!(app.omnibar.text, "");
    assert_eq!(queries(&opened), [(1, String::new(), "r1".to_string())]);
    // Until the pane answers the lane names its material.
    assert_eq!(lines(&app), ["Kept pages"]);

    let typed = app.update(Action::OmnibarChar('n'));
    assert_eq!(queries(&typed), [(2, "n".into(), "r1".into())]);
    let more = app.update(Action::OmnibarChar('o'));
    assert_eq!(queries(&more), [(3, "no".into(), "r1".into())]);
    for effect in opened.iter().chain(&typed) {
        if let Effect::SearchPane { limit, .. } = effect {
            assert!(*limit >= 1);
        }
    }
}

#[test]
fn an_answer_becomes_rows_under_its_summary_and_a_late_one_is_dropped() {
    let (mut app, _) = app_with_offer();
    app.update(Action::SearchPane);
    app.update(Action::OmnibarChar('n'));
    // Answer to the first (empty) query arrives late.
    app.accept_pane_search_answer(1, Ok(rows("r1|", "late")));
    assert_eq!(lines(&app), ["Kept pages"]);
    app.accept_pane_search_answer(2, Ok(rows("r1|n", "1 match")));
    assert_eq!(
        lines(&app),
        ["1 match", "Old notes \u{00b7} https://example.test/notes"]
    );
    assert_eq!(app.omnibar.selected, 1, "the row is selected, not the line");
    assert!(matches!(
        &app.omnibar.suggestions[1],
        Suggestion::PaneRow { id, .. } if id == "kept-1"
    ));
    // An empty summary leaves the lane naming its material above the rows.
    app.accept_pane_search_answer(2, Ok(rows("r1|n", "")));
    assert_eq!(app.omnibar.suggestions.len(), 2);
    assert_eq!(lines(&app)[0], "Kept pages");
}

#[test]
fn enter_sends_the_pick_with_the_rows_revision_and_closes_only_when_accepted() {
    let (mut app, _) = app_with_offer();
    app.update(Action::SearchPane);
    app.update(Action::OmnibarChar('n'));
    app.accept_pane_search_answer(2, Ok(rows("r1|n", "1 match")));
    let effects = app.update(Action::OmnibarCommit);
    assert!(effects.contains(&Effect::PickPaneRow {
        offer: app.pane_search.offer.clone().unwrap(),
        activation: SurfaceSearchActivation {
            revision: "r1|n".into(),
            id: "kept-1".into(),
        },
    }));
    assert!(app.omnibar.open, "the lane waits for the pane's verdict");
    // What was typed here stays out of the command history and the events.
    assert!(
        !app.events
            .iter()
            .any(|event| matches!(event, crate::observe::AppEvent::OmnibarCommitted(_)))
    );

    // A refusal stays in the lane as its status line, rows kept.
    app.accept_pane_pick(Err("That result is no longer offered.".into()));
    assert!(app.omnibar.open);
    assert_eq!(lines(&app)[0], "That result is no longer offered.");
    assert_eq!(app.omnibar.suggestions.len(), 2);
    // Accepted: the lane closes.
    app.accept_pane_pick(Ok(()));
    assert!(!app.omnibar.open);
    assert_eq!(app.omnibar.mode, OmnibarMode::Address);
}

#[test]
fn the_status_line_and_the_hint_rows_are_not_committable() {
    let (mut app, _) = app_with_offer();
    app.update(Action::SearchPane);
    app.accept_pane_search_answer(1, Ok(rows("r1|", "1 match")));
    app.omnibar.selected = 0;
    let effects = app.update(Action::OmnibarCommit);
    assert!(!effects.iter().any(|e| matches!(e, Effect::PickPaneRow { .. })));
    assert!(app.omnibar.open);
    // A click on the row lowers to the same commit.
    let clicked = app.update(Action::OmnibarCommitRow(1));
    assert!(clicked.iter().any(|e| matches!(e, Effect::PickPaneRow { .. })));
}

#[test]
fn a_stale_answer_shows_its_line_and_a_changed_revision_asks_again_with_the_same_text() {
    let (mut app, resident) = app_with_offer();
    app.update(Action::SearchPane);
    app.update(Action::OmnibarChar('n'));
    // The pane re-read its pages: it offers a new revision.
    app.publish_surface_search(resident, Some(offer("r2")));
    let resync = app.pane_search_resync();
    assert_eq!(queries(&resync), [(3, "n".into(), "r2".into())]);
    assert_eq!(app.pane_search.offer.as_ref().unwrap().search.revision, "r2");
    assert!(app.pane_search_resync().is_empty(), "nothing more to follow");

    // An answer refused as stale shows its line; with the offer already
    // adopted there is nothing new to ask.
    let refused = app.accept_pane_search_answer(3, Err(STALE_SEARCH.into()));
    assert!(queries(&refused).is_empty());
    assert_eq!(lines(&app), [STALE_SEARCH]);
    // When the app's offer moved on first, the stale refusal re-asks.
    app.publish_surface_search(resident, Some(offer("r3")));
    let again = app.accept_pane_search_answer(3, Err(STALE_SEARCH.into()));
    assert_eq!(queries(&again), [(4, "n".into(), "r3".into())]);
}

#[test]
fn a_pick_refused_as_stale_adopts_the_new_offer_and_asks_again() {
    let (mut app, resident) = app_with_offer();
    app.update(Action::SearchPane);
    app.accept_pane_search_answer(1, Ok(rows("r1|", "1 match")));
    app.publish_surface_search(resident, Some(offer("r2")));
    let effects = app.accept_pane_pick(Err(STALE_SEARCH.into()));
    assert_eq!(queries(&effects), [(2, String::new(), "r2".into())]);
    assert!(app.omnibar.open);
}

#[test]
fn when_the_pane_goes_the_lane_says_so_and_stays_open() {
    let (mut app, resident) = app_with_offer();
    app.update(Action::SearchPane);
    app.update(Action::OmnibarChar('n'));
    app.accept_pane_search_answer(2, Ok(rows("r1|n", "1 match")));
    app.publish_surface_search(resident, None);
    app.pane_search_resync();
    assert!(app.omnibar.open && app.omnibar.mode == OmnibarMode::PaneSearch);
    assert_eq!(lines(&app), ["The pane closed."]);
    assert!(app
        .omnibar
        .suggestions
        .iter()
        .all(|row| !matches!(row, Suggestion::PaneRow { .. })));
    // Typing asks nothing; a pane that comes back does not revive the lane.
    assert!(queries(&app.update(Action::OmnibarChar('x'))).is_empty());
    app.publish_surface_search(resident, Some(offer("r1")));
    assert!(app.pane_search_resync().is_empty());
    assert_eq!(lines(&app), ["The pane closed."]);
    app.update(Action::OmnibarClose);
    assert!(!app.omnibar.open);
    assert!(app.pane_search.offer.is_none());
}

#[test]
fn rows_are_buttons_for_assistive_tech_and_the_status_line_is_not() {
    let (mut app, _) = app_with_offer();
    app.update(Action::SearchPane);
    app.accept_pane_search_answer(1, Ok(rows("r1|", "1 match")));
    let tree = crate::a11y::tree_lines(&crate::a11y::project_app(&app)).join("\n");
    assert!(
        tree.contains("Old notes  \u{00b7}  https://example.test/notes"),
        "{tree}"
    );
    assert!(tree.contains("status: 1 match"), "{tree}");
    assert!(!tree.contains("button: 1 match"), "{tree}");
}

#[test]
fn locking_the_profile_drops_the_pane_answer() {
    let (mut app, _) = app_with_offer();
    app.update(Action::SearchPane);
    app.accept_pane_search_answer(1, Ok(rows("r1|", "1 match")));
    app.retire_private_custody();
    assert!(app.omnibar.suggestions.is_empty());
    assert!(app.pane_search.answer.is_none());
}
