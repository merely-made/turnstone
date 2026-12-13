// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use cambium::{DomHandle, GenetAppRunner};
use chirograph::CardValueV1;
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDom, NodeKind};
use mere_view::{MereViewModel, ViewStatus};
use tokio::sync::{mpsc, watch};

use super::super::{GraphView, LinkedRoutes, actions, coop, history, view};
use super::*;

const PAGE: &str = "https://example.org/a";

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

fn card(address: &str) -> PortableCardV1 {
    PortableCardV1 {
        title: "Field Notes".into(),
        values: vec![CardValueV1 {
            label: "Address".into(),
            value: address.into(),
        }],
        badges: Vec::new(),
        media: Vec::new(),
    }
}

fn ids(state: &State) -> Vec<String> {
    state
        .published_controls()
        .unwrap()
        .controls
        .into_iter()
        .map(|control| control.id)
        .collect()
}

fn submit(state: &mut State, id: &str, value: &str) -> Result<(), String> {
    let revision = state.published_controls().unwrap().revision;
    state.submit_control(SurfaceControlSubmission {
        revision,
        id: id.into(),
        value: value.into(),
    })
}

/// What reached the worker, in words; the resident is idle again afterwards.
fn sent(state: &mut State, incoming: &mut mpsc::Receiver<worker::Request>) -> Option<String> {
    state.completed = state.requested;
    match incoming.try_recv() {
        Ok(worker::Request::Kept(kept::Request::Refresh)) => Some("refresh".into()),
        Ok(worker::Request::Kept(kept::Request::Read)) => Some("read".into()),
        Ok(worker::Request::Kept(kept::Request::SetKeep(on))) => Some(format!("keep {on}")),
        Ok(worker::Request::Kept(kept::Request::Capture(address))) => {
            Some(format!("capture {address}"))
        },
        Ok(_) => panic!("some other request"),
        Err(_) => None,
    }
}

#[test]
fn the_kept_group_offers_what_the_keeping_state_allows() {
    let (mut state, _incoming) = state();
    // Not read yet, so neither the switch nor a page to keep.
    assert_eq!(ids(&state), [REFRESH]);
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    assert_eq!(ids(&state), [KEEP, REFRESH]);
    state.kept.set_keeping(Some(RetainedKeeping::On));
    state.record = Some(card("  "));
    assert_eq!(
        ids(&state),
        [KEEP, REFRESH],
        "a blank address is no address"
    );
    state.record = Some(card(PAGE));
    assert_eq!(ids(&state), [KEEP, REFRESH, KEEP_PAGE]);
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    assert_eq!(
        ids(&state),
        [KEEP, REFRESH],
        "keeping a page needs keeping on"
    );
    state.kept.set_keeping(Some(RetainedKeeping::Paused {
        reason: "custody locked".into(),
    }));
    assert_eq!(ids(&state), [REFRESH]);
}

#[test]
fn the_kept_group_follows_the_layout_group_and_reads_in_plain_words() {
    let (mut state, _incoming) = state();
    state.layouts = vec![("grid.default".into(), "Grid".into())];
    state.kept.set_keeping(Some(RetainedKeeping::On));
    state.record = Some(card(PAGE));
    let controls = state.published_controls().unwrap();
    let described: Vec<_> = controls
        .controls
        .iter()
        .map(|c| (c.id.as_str(), c.label.as_str(), c.group.as_str()))
        .collect();
    assert_eq!(
        described,
        [
            ("layout", "Layout", "layout"),
            (KEEP, "Keep page text", KEPT),
            (REFRESH, "Refresh kept pages", KEPT),
            (KEEP_PAGE, "Keep this page's text", KEPT),
        ]
    );
    assert_eq!(
        controls.controls[1].kind,
        SurfaceControlKind::Toggle { on: true }
    );
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    assert_eq!(
        state.published_controls().unwrap().controls[1].kind,
        SurfaceControlKind::Toggle { on: false }
    );
}

#[test]
fn the_revision_changes_with_the_keeping_state_and_the_page_that_would_be_kept() {
    let (mut state, _incoming) = state();
    let mut revisions = vec![state.published_controls().unwrap().revision];
    let mut note = |state: &State| {
        let revision = state.published_controls().unwrap().revision;
        assert!(!revisions.contains(&revision), "{revision}");
        revisions.push(revision);
    };
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    note(&state);
    state.kept.set_keeping(Some(RetainedKeeping::On));
    note(&state);
    state.record = Some(card(PAGE));
    note(&state);
    state.record = Some(card("https://example.org/b"));
    note(&state);
    state
        .kept
        .set_keeping(Some(RetainedKeeping::Paused { reason: "x".into() }));
    note(&state);
    // A new connection is a new epoch.
    state.layout_epoch = uuid::Uuid::new_v4();
    note(&state);
}

#[test]
fn a_resident_that_is_not_ready_publishes_no_kept_group() {
    let (mut state, _incoming) = state();
    state.model.status = ViewStatus::Building(mere_view::StatusNote {
        message: "Opening".into(),
        action: None,
    });
    assert_eq!(state.published_controls(), None);
    state.model.status = ViewStatus::Ready;
    state.connection = None;
    assert_eq!(state.published_controls(), None);
}

#[test]
fn each_control_sends_the_request_its_panel_button_sent() {
    let (mut state, mut incoming) = state();
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    submit(&mut state, KEEP, "on").unwrap();
    assert_eq!(
        sent(&mut state, &mut incoming).as_deref(),
        Some("keep true")
    );
    state.kept.set_keeping(Some(RetainedKeeping::On));
    submit(&mut state, KEEP, "off").unwrap();
    assert_eq!(
        sent(&mut state, &mut incoming).as_deref(),
        Some("keep false")
    );
    submit(&mut state, REFRESH, "").unwrap();
    assert_eq!(sent(&mut state, &mut incoming).as_deref(), Some("refresh"));
    state.record = Some(card(&format!("  {PAGE} ")));
    submit(&mut state, KEEP_PAGE, "").unwrap();
    assert_eq!(
        sent(&mut state, &mut incoming).as_deref(),
        Some(format!("capture {PAGE}").as_str()),
        "the focused node's address, trimmed"
    );
}

#[test]
fn a_stale_press_a_control_not_on_offer_and_a_busy_resident_are_refused_and_nothing_is_sent() {
    let (mut state, mut incoming) = state();
    state.kept.set_keeping(Some(RetainedKeeping::On));
    state.record = Some(card(PAGE));
    let revision = |state: &State| state.published_controls().unwrap().revision;
    let press = |revision: String, id: &str, value: &str| SurfaceControlSubmission {
        revision,
        id: id.into(),
        value: value.into(),
    };
    // Made for another page, or against another keeping state.
    let old = revision(&state);
    state.record = Some(card("https://example.org/b"));
    assert_eq!(
        state
            .submit_control(press(old.clone(), KEEP_PAGE, ""))
            .unwrap_err(),
        STALE_CONTROLS
    );
    state.kept.set_keeping(Some(RetainedKeeping::Off));
    assert_eq!(
        state.submit_control(press(old, REFRESH, "")).unwrap_err(),
        STALE_CONTROLS
    );
    // Not offered: a page to keep while keeping is off.
    let now = revision(&state);
    assert!(
        state
            .submit_control(press(now.clone(), KEEP_PAGE, ""))
            .is_err()
    );
    // A toggle takes on or off; a button takes no value.
    assert!(
        state
            .submit_control(press(now.clone(), KEEP, "maybe"))
            .is_err()
    );
    assert!(
        state
            .submit_control(press(now.clone(), REFRESH, "now"))
            .is_err()
    );
    // Paused: no switch.
    state
        .kept
        .set_keeping(Some(RetainedKeeping::Paused { reason: "x".into() }));
    let paused = revision(&state);
    assert!(state.submit_control(press(paused, KEEP, "on")).is_err());
    assert_eq!(sent(&mut state, &mut incoming), None);
    // Busy.
    state.requested = 1;
    let busy = submit(&mut state, REFRESH, "").unwrap_err();
    assert!(busy.contains("current operation"), "{busy}");
    assert_eq!(sent(&mut state, &mut incoming), None);
}

fn reading(state: &State, completed: u64, kept: Option<kept::Reply>) -> worker::Update {
    worker::Update::Read(Box::new(worker::Reading {
        model: state.model.clone(),
        focused: None,
        record: None,
        completed,
        kept: kept.map(Arc::new),
        offers: None,
        offer_generation: uuid::Uuid::new_v4(),
        action: None,
        history: Default::default(),
    }))
}

#[test]
fn a_ready_pane_asks_for_the_keeping_state_once_and_a_reply_is_kept_with_the_panel_closed() {
    let (mut state, mut incoming) = state();
    let update = reading(&state, 0, None);
    state.update_model(update);
    assert_eq!(sent(&mut state, &mut incoming).as_deref(), Some("read"));
    assert!(state.kept.read_asked);
    let update = reading(&state, 0, None);
    state.update_model(update);
    assert_eq!(sent(&mut state, &mut incoming), None, "once per scope");

    assert!(!state.kept.open);
    let update = reading(&state, 1, Some(kept::reply_of(RetainedKeeping::On, None)));
    // The read is still out: `sent` marked it answered to free the next send.
    state.requested = 1;
    state.completed = 0;
    state.update_model(update);
    assert_eq!(ids(&state), [KEEP, REFRESH]);
    assert_eq!(
        state.published_controls().unwrap().controls[0].kind,
        SurfaceControlKind::Toggle { on: true }
    );
}

#[test]
fn closing_the_panel_forgets_the_search_and_keeps_the_keeping_state() {
    let (mut state, _incoming) = state();
    state.kept.open = true;
    state.kept.set_keeping(Some(RetainedKeeping::On));
    state.toggle_kept();
    assert!(!state.kept.open);
    assert!(matches!(state.kept.keeping(), Some(RetainedKeeping::On)));
}

#[test]
fn the_notice_line_says_why_keeping_is_paused_or_unavailable_and_what_a_request_did() {
    let paused = kept::reply_of(
        RetainedKeeping::Paused {
            reason: "custody locked".into(),
        },
        None,
    );
    assert_eq!(
        paused.message().as_deref(),
        Some("Keeping page text is paused. custody locked")
    );
    let kept_page = kept::reply_of(
        RetainedKeeping::On,
        Some("Kept the text of https://example.org/a."),
    );
    assert_eq!(
        kept_page.message().as_deref(),
        Some("Kept the text of https://example.org/a.")
    );
    assert_eq!(kept::reply_of(RetainedKeeping::On, None).message(), None);
}

fn texts(state: State) -> Vec<String> {
    fn walk(dom: &ScriptedDom, node: genet_scripted_dom::NodeId, out: &mut Vec<String>) {
        if dom.kind(node) == NodeKind::Text {
            out.extend(dom.text(node).map(|text| text.to_string()));
        }
        for child in dom.dom_children(node) {
            walk(dom, child, out);
        }
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = GenetAppRunner::new(dom.clone(), view::view as fn(&State) -> GraphView, state);
    let dom = dom.borrow();
    let mut out = Vec::new();
    walk(&dom, runner.root(), &mut out);
    out
}

#[test]
fn the_panel_no_longer_draws_the_controls_that_moved_to_arrange() {
    let (mut state, _incoming) = state();
    state.kept.open = true;
    state.kept.set_keeping(Some(RetainedKeeping::On));
    state.record = Some(card(PAGE));
    let shown = texts(state);
    for gone in [
        "Refresh kept pages",
        "Keep page text",
        "Stop keeping page text",
        "Page address",
        "Keep this page's text",
        "Follow kept links",
        "Search text",
    ] {
        assert!(!shown.iter().any(|text| text == gone), "{gone}: {shown:?}");
    }
    assert!(
        shown.iter().any(|text| text == "Keeping page text is on."),
        "{shown:?}"
    );
    assert!(
        shown.iter().any(|text| text == "Search kept pages"),
        "{shown:?}"
    );
}

#[test]
fn the_focused_address_is_the_first_address_row_of_its_card_trimmed() {
    assert_eq!(address_of(None), None);
    assert_eq!(address_of(Some(&card(PAGE))).as_deref(), Some(PAGE));
    assert_eq!(address_of(Some(&card("  "))), None);
    let mut other = card(PAGE);
    other.values[0].label = "Title".into();
    assert_eq!(address_of(Some(&other)), None);
}
