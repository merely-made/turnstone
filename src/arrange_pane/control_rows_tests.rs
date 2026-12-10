// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use cambium::{
    SurfaceControl, SurfaceControlKind, SurfaceControlOption, SurfaceControlSubmission,
    SurfaceControls,
};
use layout_dom_api::LayoutDom;

use super::*;
use crate::panes::PaneId;

const SOURCE: PaneId = PaneId(7);

fn controls() -> SurfaceControls {
    SurfaceControls {
        revision: "r1".into(),
        controls: vec![
            SurfaceControl {
                id: "layout".into(),
                label: "Pane layout".into(),
                group: "layout".into(),
                kind: SurfaceControlKind::Choice {
                    options: vec![
                        SurfaceControlOption { id: "alpha".into(), label: "Alpha order".into() },
                        SurfaceControlOption { id: "beta".into(), label: "Beta order".into() },
                    ],
                    selected: Some("alpha".into()),
                },
            },
            SurfaceControl {
                id: "fit".into(),
                label: "Fit the pane".into(),
                group: "layout".into(),
                kind: SurfaceControlKind::Action,
            },
        ],
    }
}

fn runner(followed: Option<FollowedControls>) -> (ArrangeRunner, Rc<RefCell<ScriptedDom>>) {
    let app = App::test_stub();
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let state = ArrangeState {
        choice: Choice::of(&app),
        form: PhysicsForm::default(),
        form_note: String::new(),
        followed,
        control_status: String::new(),
        viewport_w: 0.0,
        viewport_h: 0.0,
    };
    let document = dom.borrow().document();
    let runner = ArrangeRunner::new_at(
        dom.clone(),
        document,
        arrange_view as fn(&ArrangeState) -> ArrangeView,
        state,
    );
    (runner, dom)
}

fn followed(controls: SurfaceControls) -> FollowedControls {
    FollowedControls {
        title: "Resident graph".into(),
        source: SOURCE,
        admission: uuid::Uuid::from_u128(9),
        controls,
    }
}

fn found(dom: &Rc<RefCell<ScriptedDom>>, selector: &taproot::Selector) -> Vec<genet_scripted_dom::NodeId> {
    taproot::matching_estimated_fixture(&*dom.borrow(), selector)
}

fn control(value: &str, id: &str) -> ArrangeIntent {
    ArrangeIntent::Control {
        source: SOURCE,
        admission: uuid::Uuid::from_u128(9),
        submission: SurfaceControlSubmission {
            revision: "r1".into(),
            id: id.into(),
            value: value.into(),
        },
    }
}

#[test]
fn a_published_choice_shows_under_its_group_and_the_followed_pane_s_name() {
    let (_runner, dom) = runner(Some(followed(controls())));
    let heading = taproot::Selector::class("list-section-title").containing("Layout · Resident graph");
    assert_eq!(found(&dom, &heading).len(), 1);
    for label in ["Alpha order", "Beta order", "Fit the pane"] {
        let row = taproot::Selector::class("setting-row").containing(label);
        let button = taproot::Selector::class("setting-apply").containing(label);
        let radio = taproot::Selector::class("radio").containing(label);
        assert!(
            !found(&dom, &row).is_empty() || !found(&dom, &button).is_empty() || !found(&dom, &radio).is_empty(),
            "{label}"
        );
    }
}

#[test]
fn choosing_an_option_and_applying_it_submits_that_control_to_its_publisher() {
    let (mut runner, dom) = runner(Some(followed(controls())));
    let radio = found(&dom, &taproot::Selector::class("radio").containing("Beta order"))[0];
    let _: Vec<ArrangeIntent> = runner.dispatch_click(radio, PointerClick::at((0.0, 0.0)));
    // The followed pane's rows come first, so its Apply is the first one.
    let apply = found(&dom, &taproot::Selector::class("setting-apply"))[0];
    assert_eq!(
        runner.dispatch_click(apply, PointerClick::at((0.0, 0.0))),
        vec![control("beta", "layout")]
    );
}

#[test]
fn a_published_action_is_a_button_that_submits_an_empty_value() {
    let (mut runner, dom) = runner(Some(followed(controls())));
    let button = found(&dom, &taproot::Selector::class("setting-apply").containing("Fit the pane"))[0];
    assert_eq!(
        runner.dispatch_click(button, PointerClick::at((0.0, 0.0))),
        vec![control("", "fit")]
    );
}

#[test]
fn a_followed_pane_that_publishes_none_leaves_the_pane_as_it_was() {
    let (_runner, dom) = runner(None);
    assert!(found(&dom, &taproot::Selector::class("arrange-followed-controls")).is_empty());
    let (_runner, dom) = runner(Some(followed(SurfaceControls {
        revision: "r1".into(),
        controls: Vec::new(),
    })));
    assert!(found(&dom, &taproot::Selector::class("arrange-followed-controls")).is_empty());
}

#[test]
fn a_refusal_is_shown_in_the_pane() {
    let (mut runner, dom) = runner(Some(followed(controls())));
    runner.update(|state| state.control_status = cambium::STALE_CONTROLS.into());
    let status = taproot::Selector::class("arrange-control-status").containing(cambium::STALE_CONTROLS);
    assert_eq!(found(&dom, &status).len(), 1);
}

#[test]
fn a_control_never_lowers_to_a_palette_action() {
    assert_eq!(control("beta", "layout").into_action(), None);
}