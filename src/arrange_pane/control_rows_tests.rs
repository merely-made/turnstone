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

fn own_sections(dom: &Rc<RefCell<ScriptedDom>>) -> usize {
    ["Arrangement", "Physics", "Overlays", "Sources"]
        .into_iter()
        .map(|title| found(dom, &taproot::Selector::class("list-section-title").containing(title)).len())
        .sum()
}

#[test]
fn following_published_controls_hides_arranges_own_sections_and_verbs() {
    let (_runner, dom) = runner(Some(followed(controls())));
    assert_eq!(own_sections(&dom), 0);
    assert!(found(&dom, &taproot::Selector::class("pack-switch-row")).is_empty());
    assert_eq!(found(&dom, &taproot::Selector::class("arrange-followed-controls")).len(), 1);
    let heading = taproot::Selector::class("list-section-title").containing("Layout · Resident graph");
    assert_eq!(found(&dom, &heading).len(), 1);
}

#[test]
fn own_sections_return_when_nothing_is_published() {
    let (_runner, dom) = runner(None);
    assert_eq!(own_sections(&dom), 4);
    assert!(!found(&dom, &taproot::Selector::class("pack-switch-row")).is_empty());
    let (mut live, dom) = runner(Some(followed(controls())));
    live.update(|state| state.followed = None);
    assert_eq!(own_sections(&dom), 4);
    let (_runner, dom) = runner(Some(followed(SurfaceControls {
        revision: "r1".into(),
        controls: Vec::new(),
    })));
    assert_eq!(own_sections(&dom), 4);
}

fn app_following_published_controls() -> (App, PaneId) {
    use crate::panes::{PaneContent, PaneKindId, kind};
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://resident/notes".into()));
    let resident = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            (content.kind_id().as_str() == crate::resident_graph::PANE_KIND).then_some(id)
        })
        .expect("resident graph pane");
    app.update(Action::SummonPane(PaneKindId::new(kind::ARRANGE)));
    let arrange = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            matches!(content, PaneContent::Registered(k) if k.as_str() == kind::ARRANGE)
                .then_some(id)
        })
        .expect("Arrange pane");
    app.active_pane = Some(resident);
    let record = crate::resident_graph::surface_record(
        crate::resident_graph::LABEL,
        "Resident graph: notes",
        &mere_view::ViewStatus::Ready,
        None,
        None,
    );
    assert!(app.publish_surface_record(resident, Some(record)));
    let mut published = controls();
    published.controls.push(SurfaceControl {
        id: "labels".into(),
        label: "Labels".into(),
        group: "layout".into(),
        kind: SurfaceControlKind::Toggle { on: true },
    });
    assert!(app.publish_surface_controls(resident, Some(published)));
    (app, arrange)
}

#[test]
fn arrange_rows_read_the_published_controls_and_none_of_its_own() {
    let (mut app, arrange) = app_following_published_controls();
    assert!(app.followed_controls(arrange).is_some());
    assert_eq!(
        crate::arrange_pane::arrange_rows(&app),
        vec!["Pane layout: Alpha order", "Fit the pane", "Labels: on"]
    );
    let resident = app.followed_controls(arrange).unwrap().0;
    assert!(app.publish_surface_controls(resident, None));
    let rows = crate::arrange_pane::arrange_rows(&app);
    assert!(rows.iter().any(|row| row.starts_with("Arrangement:")), "{rows:?}");
    assert!(!rows.iter().any(|row| row.starts_with("Pane layout")), "{rows:?}");
}

#[test]
fn the_drawn_pane_follows_the_published_controls_through_sync_for_pane() {
    let (mut app, arrange) = app_following_published_controls();
    let mut pane = ArrangePane::new();
    pane.sync_for_pane(&app, arrange, 480.0, 400.0);
    let dom = pane.dom_ref();
    let own = taproot::Selector::class("list-section-title").containing("Arrangement");
    assert!(taproot::matching_estimated_fixture(&*dom, &own).is_empty());
    let group = taproot::Selector::class("list-section-title").containing("Layout ·");
    assert_eq!(taproot::matching_estimated_fixture(&*dom, &group).len(), 1);
    drop(dom);
    let resident = app.followed_controls(arrange).unwrap().0;
    app.publish_surface_controls(resident, None);
    pane.sync_for_pane(&app, arrange, 480.0, 400.0);
    let dom = pane.dom_ref();
    assert_eq!(taproot::matching_estimated_fixture(&*dom, &own).len(), 1);
}

#[test]
fn a_refusal_is_shown_in_the_pane() {
    let (mut runner, dom) = runner(Some(followed(controls())));
    runner.update(|state| state.control_status = cambium::STALE_CONTROLS.into());
    let status = taproot::Selector::class("arrange-control-status").containing(cambium::STALE_CONTROLS);
    assert_eq!(found(&dom, &status).len(), 1);
}

#[test]
fn the_kept_group_shows_as_a_toggle_and_two_bare_labels_and_each_use_is_submitted() {
    use crate::resident_graph::{KEEP_PAGE, KEPT, REFRESH, with_kept};
    let on = chirograph::RetainedKeeping::On;
    let mut published = with_kept(None, "epoch", Some(&on), Some("https://example.org/a"));
    assert!(published.controls.iter().all(|control| control.group == KEPT));
    assert_eq!(
        published.controls.iter().map(row_text).collect::<Vec<_>>(),
        ["Keep page text: on", "Refresh kept pages", "Keep this page's text"]
    );
    published.revision = "r1".into();
    let (mut runner, dom) = runner(Some(followed(published)));
    let heading = taproot::Selector::class("list-section-title").containing("Kept · Resident graph");
    assert_eq!(found(&dom, &heading).len(), 1);
    for (label, id) in [("Refresh kept pages", REFRESH), ("Keep this page's text", KEEP_PAGE)] {
        let button = found(&dom, &taproot::Selector::class("setting-apply").containing(label))[0];
        assert_eq!(
            runner.dispatch_click(button, PointerClick::at((0.0, 0.0))),
            vec![control("", id)]
        );
    }
    let toggle = found(&dom, &taproot::Selector::class("setting-label").containing("Keep page text"));
    assert!(!toggle.is_empty());
}

#[test]
fn a_control_never_lowers_to_a_palette_action() {
    assert_eq!(control("beta", "layout").into_action(), None);
}