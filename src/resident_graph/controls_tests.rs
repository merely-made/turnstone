// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use cambium::{DomHandle, GenetAppRunner, SurfaceControlKind};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDom, NodeKind};
use mere_view::{MereViewEvent, MereViewModel, NodeEntry, NodeState};
use tokio::sync::{mpsc, watch};

use super::super::kept_controls::{KEPT, REFRESH};
use super::super::{GraphView, LinkedRoutes, actions, coop, history, kept, view};
use super::*;

const GRID: &str = "grid.default";

fn layouts() -> Vec<(String, String)> {
    [
        ("spectral.default", "Spectral"),
        (GRID, "Grid"),
        ("phyllotaxis.default", "Spiral"),
    ]
    .map(|(id, label)| (id.to_owned(), label.to_owned()))
    .into()
}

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
            layout: "spectral.default".into(),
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
        layouts: layouts(),
        layout_epoch: uuid::Uuid::new_v4(),
        coop: coop::OwnerPanel::new("notes".into()),
        size: (1, 1),
    };
    (state, incoming)
}

fn submission(state: &State, value: &str) -> SurfaceControlSubmission {
    SurfaceControlSubmission {
        revision: state.published_controls().unwrap().revision,
        id: LAYOUT.into(),
        value: value.into(),
    }
}

fn asked(incoming: &mut mpsc::Receiver<worker::Request>) -> Option<String> {
    match incoming.try_recv() {
        Ok(worker::Request::Graph(MereViewRequest::Layout(id))) => Some(id),
        Ok(_) => panic!("some other request"),
        Err(_) => None,
    }
}

fn layout_buttons(state: State) -> usize {
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let _runner = GenetAppRunner::new(dom.clone(), view::view as fn(&State) -> GraphView, state);
    let dom = dom.borrow();
    taproot::matching_estimated_fixture(&*dom, &taproot::Selector::class("mere-view-layouts"))
        .iter()
        .map(|group| dom.dom_children(*group).count())
        .sum()
}

#[test]
fn the_resident_publishes_its_layout_as_one_choice_with_the_current_one_selected() {
    let (state, _incoming) = state();
    let controls = state.published_controls().unwrap();
    let [layout, refresh] = controls.controls.as_slice() else {
        panic!("the layout choice, then the kept group's refresh");
    };
    assert_eq!((refresh.id.as_str(), refresh.group.as_str()), (REFRESH, KEPT));
    assert_eq!((layout.id.as_str(), layout.group.as_str()), (LAYOUT, LAYOUT));
    let SurfaceControlKind::Choice { options, selected } = &layout.kind else {
        panic!("a choice");
    };
    assert_eq!(
        options.iter().map(|o| o.label.as_str()).collect::<Vec<_>>(),
        ["Spectral", "Grid", "Spiral"]
    );
    assert_eq!(selected.as_deref(), Some("spectral.default"));
}

#[test]
fn choosing_an_option_asks_the_resident_for_that_layout_and_the_next_reading_shows_it() {
    let (mut state, mut incoming) = state();
    let before = state.published_controls().unwrap();
    state.submit_control(submission(&state, GRID)).unwrap();
    assert_eq!(asked(&mut incoming).as_deref(), Some(GRID));
    // The resident answers with the layout in force; the choice follows it.
    state.model.layout = GRID.into();
    let after = state.published_controls().unwrap();
    assert_ne!(after.revision, before.revision);
    let SurfaceControlKind::Choice { selected, .. } = &after.controls[0].kind else {
        panic!("a choice");
    };
    assert_eq!(selected.as_deref(), Some(GRID));
}

#[test]
fn a_submission_against_older_controls_is_refused_and_says_so() {
    let (mut state, mut incoming) = state();
    let old = submission(&state, GRID);
    state.model.layout = "phyllotaxis.default".into();
    assert_eq!(state.submit_control(old).unwrap_err(), STALE_CONTROLS);
    let old = submission(&state, GRID);
    state.layout_epoch = uuid::Uuid::new_v4();
    assert_eq!(state.submit_control(old).unwrap_err(), STALE_CONTROLS);
    assert_eq!(asked(&mut incoming), None);
}

#[test]
fn an_option_that_is_not_offered_and_a_busy_resident_are_refused_and_nothing_is_sent() {
    let (mut state, mut incoming) = state();
    assert!(state.submit_control(submission(&state, "hexagon")).is_err());
    state.requested = 1;
    let busy = state.submit_control(submission(&state, GRID)).unwrap_err();
    assert!(busy.contains("current operation"), "{busy}");
    assert_eq!(asked(&mut incoming), None);
}

#[test]
fn a_resident_that_is_not_ready_publishes_nothing_and_a_ready_one_with_no_layouts_only_the_kept_group() {
    let (mut state, _incoming) = state();
    state.model.status = ViewStatus::Building(mere_view::StatusNote {
        message: "Opening".into(),
        action: None,
    });
    assert_eq!(state.published_controls(), None);
    state.model.status = ViewStatus::Ready;
    state.layouts.clear();
    let controls = state.published_controls().unwrap();
    let [refresh] = controls.controls.as_slice() else {
        panic!("only the kept group's refresh");
    };
    assert_eq!(refresh.id, REFRESH);
}

#[test]
fn the_bar_draws_no_layout_button_once_the_layouts_are_published() {
    // What the bar drew before: the model carried the layouts.
    let (mut drawn, _incoming) = state();
    drawn.model.layouts = layouts();
    assert_eq!(layout_buttons(drawn), 3);

    // A resident reading puts the layouts in the published list instead.
    let (mut state, _incoming) = state();
    state.layouts.clear();
    let mut model = state.model.clone();
    model.layouts = layouts();
    state.update_model(worker::Update::Read(Box::new(worker::Reading {
        model,
        focused: None,
        record: None,
        completed: 0,
        kept: None,
        offers: None,
        offer_generation: uuid::Uuid::new_v4(),
        action: None,
        history: Default::default(),
    })));
    assert_eq!(state.layouts, layouts());
    assert!(state.model.layouts.is_empty());
    assert!(state.published_controls().is_some());
    assert_eq!(layout_buttons(state), 0);
}
fn with_nodes(state: &mut State) {
    state.size = (800, 600);
    state.model.graph.nodes = ["a", "b", "c"]
        .map(|key| NodeEntry {
            key: key.into(),
            label: key.into(),
            state: NodeState::Available,
        })
        .into();
}

fn press(_state: &State, revision: String) -> SurfaceControlSubmission {
    SurfaceControlSubmission {
        revision,
        id: FIT.into(),
        value: String::new(),
    }
}

fn camera(state: &State) -> cambium::scope_navigation::ScopeCamera {
    state.view.camera_bookmark().expect("a mounted canvas")
}

fn mount(state: &mut State) {
    state.view.lay_out(&state.model, state.size.0, state.size.1);
    let _leaf = state.mere_view().paint_leaf(crate::resident_graph::node_color);
}

fn drawn_fit_buttons(state: State) -> usize {
    fn count(dom: &ScriptedDom, node: genet_scripted_dom::NodeId) -> usize {
        let own = usize::from(
            dom.kind(node) == NodeKind::Text && dom.text(node).as_deref() == Some("Fit graph"),
        );
        own + dom.dom_children(node).map(|child| count(dom, child)).sum::<usize>()
    }
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let runner = GenetAppRunner::new(dom.clone(), view::view as fn(&State) -> GraphView, state);
    let dom = dom.borrow();
    count(&dom, runner.root())
}

#[test]
fn fit_graph_is_published_after_the_layout_choice_when_the_graph_has_nodes() {
    let (mut state, _incoming) = state();
    let without = state.published_controls().unwrap();
    with_nodes(&mut state);
    let with = state.published_controls().unwrap();
    assert_ne!(with.revision, without.revision);
    let [layout, fit, _refresh] = with.controls.as_slice() else {
        panic!("layout, fit, then the kept group");
    };
    assert_eq!(layout.id, LAYOUT);
    assert_eq!(
        (fit.id.as_str(), fit.label.as_str(), fit.group.as_str(), &fit.kind),
        (FIT, "Fit graph", LAYOUT, &SurfaceControlKind::Action)
    );
}

#[test]
fn a_graph_with_no_layouts_publishes_fit_and_the_kept_group() {
    let (mut state, _incoming) = state();
    state.layouts.clear();
    let ids = |state: &State| -> Vec<String> {
        state.published_controls().unwrap().controls.into_iter().map(|c| c.id).collect()
    };
    assert_eq!(ids(&state), [REFRESH]);
    with_nodes(&mut state);
    assert_eq!(ids(&state), [FIT, REFRESH]);
    state.model.hide_graph = true;
    assert_eq!(ids(&state), [REFRESH]);
}

#[test]
fn pressing_fit_refits_this_panes_camera_and_asks_the_resident_for_nothing() {
    let (mut state, mut incoming) = state();
    with_nodes(&mut state);
    mount(&mut state);
    let fitted = camera(&state);
    state
        .view
        .apply_and_lay_out(MereViewEvent::CameraZoom((80., 65.), -140.), &state.model, 800, 600);
    assert_ne!(camera(&state), fitted);
    // Even while the resident is busy: the bar's button never asked it.
    state.requested = 1;
    let revision = state.published_controls().unwrap().revision;
    state.submit_control(press(&state, revision)).unwrap();
    assert_eq!(camera(&state), fitted);
    assert_eq!(asked(&mut incoming), None);
}

#[test]
fn a_stale_fit_press_is_refused_and_leaves_the_camera_alone() {
    let (mut state, _incoming) = state();
    with_nodes(&mut state);
    mount(&mut state);
    let old = press(&state, state.published_controls().unwrap().revision);
    state.model.layout = GRID.into();
    state
        .view
        .apply_and_lay_out(MereViewEvent::CameraZoom((80., 65.), -140.), &state.model, 800, 600);
    let zoomed = camera(&state);
    assert_eq!(state.submit_control(old).unwrap_err(), STALE_CONTROLS);
    assert_eq!(camera(&state), zoomed);
    // Pressed with a value, or with no graph to fit, it is refused too.
    let mut with_value = press(&state, state.published_controls().unwrap().revision);
    with_value.value = "now".into();
    assert!(state.submit_control(with_value).is_err());
    state.model.graph.nodes.clear();
    let revision = state.published_controls().unwrap().revision;
    assert!(state.submit_control(press(&state, revision)).is_err());
}

#[test]
fn a_layout_choice_still_works_beside_fit() {
    let (mut state, mut incoming) = state();
    with_nodes(&mut state);
    state.submit_control(submission(&state, GRID)).unwrap();
    assert_eq!(asked(&mut incoming).as_deref(), Some(GRID));
}

#[test]
fn the_drawn_model_withholds_fit_graph_from_the_bar() {
    let (mut drawn, _incoming) = state();
    with_nodes(&mut drawn);
    assert_eq!(drawn_fit_buttons(drawn), 1, "the bar draws it unless withheld");

    let (mut state, _incoming) = state();
    with_nodes(&mut state);
    let mut model = state.model.clone();
    model.layouts = layouts();
    state.update_model(worker::Update::Read(Box::new(worker::Reading {
        model,
        focused: None,
        record: None,
        completed: 0,
        kept: None,
        offers: None,
        offer_generation: uuid::Uuid::new_v4(),
        action: None,
        history: Default::default(),
    })));
    assert!(state.model.hide_fit);
    assert!(state.published_controls().unwrap().controls.iter().any(|c| c.id == FIT));
    assert_eq!(drawn_fit_buttons(state), 0);
}
