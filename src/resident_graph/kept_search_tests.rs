// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::sync::{Arc, Mutex};

use chirograph::{ProjectionSession, RetainedKeeping, RetainedPagesLimits};
use graphshell_host::goal_surface::{
    RetainedPages, door,
    fixture::{self, STARTER},
};
use mere_view::{MereViewModel, ViewStatus};
use tokio::sync::{mpsc, watch};

use super::super::{LinkedRoutes, actions, coop, history};
use super::*;

fn state() -> (State, mpsc::Receiver<worker::Request>) {
    let (requests, incoming) = mpsc::channel(1);
    let (_outgoing, updates) = watch::channel(worker::Update::Opening);
    let state = State {
        linked_routes: LinkedRoutes::default(),
        route: Err("fixture".into()),
        domain: "notes".into(),
        target: None,
        saved_revision: None,
        wake: Arc::new(|| {}),
        open_address: Arc::new(|_| {}),
        open_kept: Arc::new(|_| {}),
        save_revision: Arc::new(|_| {}),
        connection: Some(worker::Connection { requests, updates }),
        model: MereViewModel {
            title: "notes".into(),
            status: ViewStatus::Ready,
            ..Default::default()
        },
        view: Default::default(),
        focused: None,
        record: None,
        requested: 0,
        completed: 0,
        history: history::HistoryState::default(),
        kept: kept::Panel::default(),
        actions: actions::Panel::default(),
        action_generation: uuid::Uuid::new_v4(),
        offer_generation: uuid::Uuid::new_v4(),
        layouts: Vec::new(),
        layout_epoch: uuid::Uuid::new_v4(),
        coop: coop::OwnerPanel::new("notes".into()),
        size: (1, 1),
    };
    (state, incoming)
}

fn hold(state: &mut State, pages: &RetainedPages, keeping: RetainedKeeping) {
    let wire = door::to_wire(
        pages,
        ProjectionSession("mere.graph".into()),
        RetainedPagesLimits::default().effective(),
        keeping,
    );
    state.kept.apply(&kept::reply_from_wire(wire));
}

async fn holding() -> (State, mpsc::Receiver<worker::Request>, RetainedPages) {
    let pages = fixture::pages().await;
    let (mut state, incoming) = state();
    hold(&mut state, &pages, RetainedKeeping::On);
    (state, incoming, pages)
}

fn query(state: &State, text: &str, limit: usize) -> SurfaceSearchQuery {
    SurfaceSearchQuery {
        revision: state.published_search().unwrap().revision,
        text: text.into(),
        limit,
    }
}

fn pick(rows: &SurfaceSearchRows, id: &str) -> SurfaceSearchActivation {
    SurfaceSearchActivation {
        revision: rows.revision.clone(),
        id: id.into(),
    }
}

fn opened(state: &mut State) -> Arc<Mutex<Vec<KeptCopy>>> {
    let sink = Arc::new(Mutex::new(Vec::new()));
    let seen = sink.clone();
    state.open_kept = Arc::new(move |copy| seen.lock().unwrap().push(copy));
    sink
}

#[test]
fn the_search_is_offered_while_ready_and_keeping_is_known() {
    let (mut state, _incoming) = state();
    assert_eq!(state.published_search(), None, "keeping not read yet");
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    let offer = state.published_search().unwrap();
    assert_eq!(
        (offer.label.as_str(), offer.prompt.as_str()),
        ("Kept pages", "Search kept pages")
    );
    state
        .kept
        .set_keeping(Some(RetainedKeeping::Paused { reason: "x".into() }));
    assert!(state.published_search().is_some());
    state.model.status = ViewStatus::Building(mere_view::StatusNote {
        message: "Opening".into(),
        action: None,
    });
    assert_eq!(state.published_search(), None);
    state.model.status = ViewStatus::Ready;
    state.connection = None;
    assert_eq!(state.published_search(), None);
}

#[tokio::test]
async fn the_revision_changes_with_the_held_pages_and_the_scope_and_not_otherwise() {
    let (mut state, _incoming, pages) = holding().await;
    let held = state.published_search().unwrap().revision;
    // The same pages again, and a keeping switch, change nothing.
    hold(&mut state, &pages, RetainedKeeping::On);
    assert_eq!(state.published_search().unwrap().revision, held);
    hold(&mut state, &pages, RetainedKeeping::Off);
    assert_eq!(state.published_search().unwrap().revision, held);
    // Pages dropped, then held again, are different pages each time.
    hold(
        &mut state,
        &pages,
        RetainedKeeping::Paused { reason: "x".into() },
    );
    let paused = state.published_search().unwrap().revision;
    assert_ne!(paused, held);
    hold(&mut state, &pages, RetainedKeeping::On);
    let back = state.published_search().unwrap().revision;
    assert!(back != held && back != paused);
    state.kept.reset_scope();
    state.kept.set_keeping(Some(RetainedKeeping::On));
    assert_ne!(state.published_search().unwrap().revision, back);
    // A new connection is a new epoch.
    let before = state.published_search().unwrap().revision;
    state.layout_epoch = uuid::Uuid::new_v4();
    assert_ne!(state.published_search().unwrap().revision, before);
}

#[tokio::test]
async fn a_query_is_answered_from_the_held_pages_in_the_panels_words() {
    let (mut state, _incoming, _pages) = holding().await;
    let rows = state.search(query(&state, "  refrigerate ", 20)).unwrap();
    assert_eq!(rows.summary, "1 match");
    let [row] = rows.rows.as_slice() else {
        panic!("{rows:?}");
    };
    let page = state.kept.page(&row.id).unwrap();
    assert_eq!(page.url, STARTER);
    assert_eq!(
        row.title,
        page.title.clone().unwrap_or_else(|| page.url.clone())
    );
    assert_eq!(
        row.detail,
        page.title
            .as_ref()
            .filter(|title| **title != page.url)
            .map(|_| page.url.clone())
    );
    assert!(rows.revision.contains("refrigerate"));
    let none = state.search(query(&state, "zzzzqqqq", 20)).unwrap();
    assert_eq!(
        (none.rows.len(), none.summary.as_str()),
        (0, "No kept pages matched.")
    );
    assert_ne!(
        none.revision, rows.revision,
        "the query is part of the stamp"
    );
    let capped = state.search(query(&state, "refrigerate", 0)).unwrap();
    assert!(capped.rows.is_empty());
}

#[tokio::test]
async fn paused_keeping_holds_no_pages_and_says_nothing_of_matches() {
    let (mut state, _incoming, pages) = holding().await;
    hold(
        &mut state,
        &pages,
        RetainedKeeping::Paused { reason: "x".into() },
    );
    let rows = state.search(query(&state, "refrigerate", 20)).unwrap();
    assert!(rows.rows.is_empty());
    assert_eq!(rows.summary, "");
}

#[tokio::test]
async fn empty_text_answers_nothing_and_asks_for_fresh_pages_once_when_idle() {
    let (mut state, mut incoming, _pages) = holding().await;
    let rows = state.search(query(&state, "   ", 20)).unwrap();
    assert_eq!((rows.rows.len(), rows.summary.as_str()), (0, ""));
    assert!(matches!(
        incoming.try_recv(),
        Ok(worker::Request::Kept(kept::Request::Read))
    ));
    assert_eq!(state.requested, 1);
    // The read is out: another empty query sends nothing more.
    state.search(query(&state, "", 20)).unwrap();
    assert!(incoming.try_recv().is_err());
}

#[tokio::test]
async fn a_query_made_for_other_results_is_refused() {
    let (mut state, _incoming, pages) = holding().await;
    let old = query(&state, "refrigerate", 20);
    hold(
        &mut state,
        &pages,
        RetainedKeeping::Paused { reason: "x".into() },
    );
    hold(&mut state, &pages, RetainedKeeping::On);
    assert_eq!(state.search(old).unwrap_err(), STALE_SEARCH);
    state.connection = None;
    assert!(state.search(query_of("x")).is_err());
}

fn query_of(revision: &str) -> SurfaceSearchQuery {
    SurfaceSearchQuery {
        revision: revision.into(),
        text: "x".into(),
        limit: 5,
    }
}

#[tokio::test]
async fn picking_a_row_hands_that_page_to_the_host_as_a_kept_copy() {
    let (mut state, _incoming, _pages) = holding().await;
    let sink = opened(&mut state);
    let rows = state.search(query(&state, "refrigerate", 20)).unwrap();
    let id = rows.rows[0].id.clone();
    state.activate_search_row(pick(&rows, &id)).unwrap();
    let page = state.kept.page(&id).unwrap();
    let expected = KeptCopy {
        address: STARTER.into(),
        title: page.title.clone(),
        version: page.current.clone(),
        text: page.versions[&page.current].clone(),
        domain: "notes".into(),
    };
    assert!(expected.text.contains("refrigerate"));
    assert_eq!(*sink.lock().unwrap(), [expected]);
}

#[tokio::test]
async fn a_pick_is_refused_when_nothing_was_answered_the_row_is_unknown_or_the_pages_moved() {
    let (mut state, _incoming, pages) = holding().await;
    let sink = opened(&mut state);
    let nothing = SurfaceSearchActivation {
        revision: "x".into(),
        id: "y".into(),
    };
    assert_eq!(
        state.activate_search_row(nothing).unwrap_err(),
        STALE_SEARCH
    );
    let rows = state.search(query(&state, "refrigerate", 20)).unwrap();
    let id = rows.rows[0].id.clone();
    assert!(state.activate_search_row(pick(&rows, "not-a-row")).is_err());
    let other = SurfaceSearchActivation {
        revision: "another".into(),
        id: id.clone(),
    };
    assert_eq!(state.activate_search_row(other).unwrap_err(), STALE_SEARCH);
    hold(
        &mut state,
        &pages,
        RetainedKeeping::Paused { reason: "x".into() },
    );
    hold(&mut state, &pages, RetainedKeeping::On);
    assert_eq!(
        state.activate_search_row(pick(&rows, &id)).unwrap_err(),
        STALE_SEARCH
    );
    assert!(sink.lock().unwrap().is_empty());
}

#[tokio::test]
async fn partial_held_pages_say_so_after_the_summary() {
    let (mut state, _incoming, _pages) = holding().await;
    state.kept.set_partial(true);
    let answer = state.search(query(&state, "refrigerate", 8)).unwrap();
    assert!(answer.summary.ends_with(PARTIAL), "{}", answer.summary);
    assert!(answer.summary.len() > PARTIAL.len(), "{}", answer.summary);
    // With nothing typed there is no summary, so the sentence stands alone.
    let empty = state.search(query(&state, "", 8)).unwrap();
    assert_eq!(empty.summary, PARTIAL);
    state.kept.set_partial(false);
    let whole = state.search(query(&state, "refrigerate", 8)).unwrap();
    assert!(!whole.summary.contains(PARTIAL), "{}", whole.summary);
}
