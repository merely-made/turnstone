// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A surface the host spawned and routed itself, held in the same content as
//! a document: one command API reaches its web plane, and the host keeps the
//! producer for the work the content does not wrap.

use super::*;
use crate::surface::{Rect, SurfaceId, SurfaceKind};
use std::sync::{Arc, Mutex};

use inker::routing::{EngineRouteDecision, SurfaceContract, SurfaceContractMode, SurfaceTargetId};
use inker::{
    Cookie, FocusReason, KeyboardEvent, MouseEvent, SessionNavigationCommand, SessionSpawnRequest,
    SurfaceError, SurfaceFrame, SurfaceProducer, SurfaceSettings, WebSurface, WebSurfaceEvent,
};
use pelt_core::{PeltContent, PeltLane, PeltRoute, PeltRouteSource, PeltRouteState};

type Calls = Arc<Mutex<Vec<String>>>;

/// A web page that records every control it receives and reports one title.
struct Page {
    calls: Calls,
    pointers: Arc<Mutex<Vec<inker::PointerEvent>>>,
    acquisitions: Arc<std::sync::atomic::AtomicUsize>,
    title: Option<String>,
    fail_offset: Option<(i32, i32)>,
}

struct OverlapDocument {
    inputs: Arc<Mutex<Vec<inker::SessionInput>>>,
    submit: bool,
}

struct CallerCaptureFixture {
    app: crate::app::App,
    contents: super::super::content_pool::NodeDocuments,
    window: u64,
    nodes: [uuid::Uuid; 2],
    surfaces: [Surface; 2],
    pointers: [Arc<Mutex<Vec<inker::PointerEvent>>>; 2],
    inputs: [Arc<Mutex<Vec<inker::SessionInput>>>; 2],
    buttons: HashMap<u64, PointerButtons>,
    /// The window's layout scale the placements are registered at.
    scale: f64,
}

/// The primary native caller below its chrome/modal/context admission gates.
/// It uses the actual App plan, NodeDocuments and Pelt pool. Only renderer and
/// OS cursor/redraw effects are absent. In particular this fixture does not
/// call content_press_target directly or assume that every hit is Content.
struct PrimaryPaneCaptureFixture {
    content: CallerCaptureFixture,
    capture: Option<SurfaceKind>,
    delivered: Vec<(ContentKey, bool)>,
    cancellation_capture: Vec<Option<SurfaceKind>>,
}

/// An independent receiver with observable focus and Drop, used only by the
/// interception controls. The original native fixtures and tests stay intact.
struct InterceptionPage {
    page: Page,
    lifetime: Calls,
}

/// Lens caller below native bookkeeping, with a recording retained pane
/// receiver. App plans, content pool and both production admission/terminal
/// seams are real; only the contributed renderer and native Window are absent.
struct LensPaneCustodyFixture {
    content: CallerCaptureFixture,
    admitted: Option<super::super::input::ContributedPointer>,
    capture: Option<SurfaceKind>,
    pane_events: Vec<(PointerPhase, u64, (f32, f32))>,
    generation: u64,
}

#[path = "window_input_tests/document_text_input_geometry_maps_current_shared_caret_cases.rs"]
mod document_text_input_geometry_maps_current_shared_caret_cases;
#[path = "window_input_tests/review_input_touch_second_appearance_coordinates_and_sensors_cases.rs"]
mod review_input_touch_second_appearance_coordinates_and_sensors_cases;
#[path = "window_input_tests/review_native_interception_lens_admitted_chord_precedes_fresh_cases.rs"]
mod review_native_interception_lens_admitted_chord_precedes_fresh_cases;
#[path = "window_input_tests/review_overlap_native_reader_appearances_wheel_mutates_only_cases.rs"]
mod review_overlap_native_reader_appearances_wheel_mutates_only_cases;

#[path = "window_input_tests/impl_surface_producer_for_page.rs"]
mod impl_surface_producer_for_page;
#[path = "window_input_tests/impl_web_surface_for_page.rs"]
mod impl_web_surface_for_page;
#[path = "window_input_tests/page_record.rs"]
mod page_record;
#[path = "window_input_tests/route.rs"]
mod route;
use route::route;
#[path = "window_input_tests/hosted.rs"]
mod hosted;
use hosted::hosted;
#[path = "window_input_tests/key.rs"]
mod key;
use key::key;
#[path = "window_input_tests/appearance.rs"]
mod appearance;
use appearance::appearance;
#[path = "window_input_tests/placed.rs"]
mod placed;
use placed::placed;
#[path = "window_input_tests/touch_pool.rs"]
mod touch_pool;
use touch_pool::touch_pool;
#[path = "window_input_tests/touch.rs"]
mod touch;
use touch::touch;
#[path = "window_input_tests/window_keyboard_case.rs"]
mod window_keyboard_case;
use window_keyboard_case::window_keyboard_case;
#[path = "window_input_tests/keyboard.rs"]
mod keyboard;
use keyboard::keyboard;
#[path = "window_input_tests/native_mouse.rs"]
mod native_mouse;
use native_mouse::native_mouse;
#[path = "window_input_tests/cancelled_native_mouse_case.rs"]
mod cancelled_native_mouse_case;
use cancelled_native_mouse_case::cancelled_native_mouse_case;
#[path = "window_input_tests/bookkeeping_with_existing_mouse_capture.rs"]
mod bookkeeping_with_existing_mouse_capture;
use bookkeeping_with_existing_mouse_capture::bookkeeping_with_existing_mouse_capture;
#[path = "window_input_tests/overlap_surface_pool.rs"]
mod overlap_surface_pool;
use overlap_surface_pool::overlap_surface_pool;
#[path = "window_input_tests/impl_inker_document_session_netrender_scene.rs"]
mod impl_inker_document_session_netrender_scene;
#[path = "window_input_tests/overlap_native_document_effect.rs"]
mod overlap_native_document_effect;
use overlap_native_document_effect::overlap_native_document_effect;
#[path = "window_input_tests/caller_capture_fixture_new.rs"]
mod caller_capture_fixture_new;
#[path = "window_input_tests/caller_capture_gesture.rs"]
mod caller_capture_gesture;
use caller_capture_gesture::caller_capture_gesture;
#[path = "window_input_tests/caller_capture_effect.rs"]
mod caller_capture_effect;
use caller_capture_effect::caller_capture_effect;
#[path = "window_input_tests/caller_capture_retirement.rs"]
mod caller_capture_retirement;
use caller_capture_retirement::caller_capture_retirement;
#[path = "window_input_tests/impl_super_super_input_primary_pointer_host.rs"]
mod impl_super_super_input_primary_pointer_host;
#[path = "window_input_tests/primary_pane_capture_fixture_new.rs"]
mod primary_pane_capture_fixture_new;
#[path = "window_input_tests/primary_pane_chord.rs"]
mod primary_pane_chord;
use primary_pane_chord::primary_pane_chord;
#[path = "window_input_tests/primary_no_hit_chord.rs"]
mod primary_no_hit_chord;
use primary_no_hit_chord::primary_no_hit_chord;
#[path = "window_input_tests/impl_drop_for_interception_page.rs"]
mod impl_drop_for_interception_page;
#[path = "window_input_tests/impl_surface_producer_for_interception_page.rs"]
mod impl_surface_producer_for_interception_page;
#[path = "window_input_tests/interception_page.rs"]
mod interception_page;
#[path = "window_input_tests/primary_pane_capture_fixture_open_primary_decision.rs"]
mod primary_pane_capture_fixture_open_primary_decision;
use interception_page::interception_page;
#[path = "window_input_tests/impl_super_super_input_primary_press_admission.rs"]
mod impl_super_super_input_primary_press_admission;
#[path = "window_input_tests/interception_fixture.rs"]
mod interception_fixture;
use interception_fixture::interception_fixture;
#[path = "window_input_tests/assert_interception_retired.rs"]
mod assert_interception_retired;
use assert_interception_retired::assert_interception_retired;
#[path = "window_input_tests/interception_bookkeeping.rs"]
mod interception_bookkeeping;
use interception_bookkeeping::interception_bookkeeping;
#[path = "window_input_tests/lens_fresh_pane.rs"]
mod lens_fresh_pane;
use lens_fresh_pane::lens_fresh_pane;
#[path = "window_input_tests/lens_interception_chord.rs"]
mod lens_interception_chord;
use lens_interception_chord::lens_interception_chord;
#[path = "window_input_tests/impl_super_super_lens_lens_pane_pointer.rs"]
mod impl_super_super_lens_lens_pane_pointer;
#[path = "window_input_tests/lens_pane_custody_fixture_new.rs"]
mod lens_pane_custody_fixture_new;
#[path = "window_input_tests/modal_touch_open.rs"]
mod modal_touch_open;
use modal_touch_open::modal_touch_open;
#[path = "window_input_tests/modal_touch_close.rs"]
mod modal_touch_close;
use modal_touch_close::modal_touch_close;
#[path = "window_input_tests/modal_touch_delivery.rs"]
mod modal_touch_delivery;
use modal_touch_delivery::modal_touch_delivery;
#[path = "window_input_tests/modal_touch_terminal.rs"]
mod modal_touch_terminal;
use modal_touch_terminal::modal_touch_terminal;

#[test]
fn hosted_input_and_visibility_follow_one_live_admission_across_windows() {
    use super::super::content_pool::NodeDocuments;
    let node = uuid::Uuid::new_v4();
    let calls = Calls::default();
    let mut pages = NodeDocuments::default();
    pages.insert(node, hosted(&calls));
    let id = SurfaceId(81);
    let focus = FocusTarget::Content {
        node,
        appearance: id,
    };
    let mut lens = placed(ContentKey::Node(node), 2, 10., true);
    lens.scale_factor = 2.;
    let plan = [
        (SurfaceId(9), placed(ContentKey::Node(node), 0, 1., false)),
        (id, lens),
    ];
    pages.sync_hosted(&plan);
    pages.pool.set_placements(plan.clone());
    assert_eq!(pages.hosted_ime_target(focus, 2), Some(node));
    assert!(pages.hosted_ime_target(focus, 0).is_none());
    assert!(!pages.deliver_hosted_ime(focus, 0, inker::SessionIme::Commit("wrong".into())));
    assert!(pages.deliver_hosted_ime(
        focus,
        2,
        inker::SessionIme::Preedit {
            text: "a🎵中".into(),
            selection: Some((1, 5)),
        }
    ));
    pages.sync_hosted(&plan[1..]);
    pages.sync_hosted(&[]);
    pages.sync_hosted(&[]);
    assert!(pages.hosted_ime_target(focus, 2).is_none());
    pages.insert(node, hosted(&calls));
    assert!(pages.hosted_ime_target(focus, 2).is_none());
    let calls = calls.lock().unwrap();
    assert_eq!(calls.iter().filter(|c| *c == "visible true").count(), 1);
    assert_eq!(calls.iter().filter(|c| *c == "visible false").count(), 1);
    assert_eq!(calls.iter().filter(|c| *c == "scale 2").count(), 1);
    assert!(calls.iter().any(|c| c.contains("Some((1, 2))")));
    assert!(calls.iter().any(|c| c == "ime Cancel"));
    assert!(calls.iter().all(|c| !c.contains("wrong")));
}

#[test]
fn two_windows_present_the_same_mailbox_without_resizing_on_redraw() {
    use super::super::content_pool::NodeDocuments;
    let node = uuid::Uuid::new_v4();
    let calls = Calls::default();
    let acquisitions = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut pages = NodeDocuments::default();
    pages.insert(
        node,
        PeltContent::from_surface(
            Box::new(Page {
                calls: calls.clone(),
                pointers: Default::default(),
                acquisitions: acquisitions.clone(),
                fail_offset: None,
                title: None,
            }),
            (640, 480),
            route(),
        ),
    );
    let key = ContentKey::Node(node);
    let main = SurfaceId(11);
    let lens = SurfaceId(12);
    let mut focused = placed(key.clone(), 2, 12., true);
    focused.scale_factor = 2.;
    let mut plan = vec![(main, placed(key, 0, 1., false)), (lens, focused)];
    pages.sync_hosted(&plan);
    pages.pool.set_placements(plan.clone());
    assert!(pages.acquire_direct(node).unwrap().is_none());
    for id in [main, lens, main] {
        assert!(matches!(
            pages.paint_frame(node, &id),
            Some(pelt_core::PeltLayer::Surface(Ok(None)))
        ));
    }
    assert_eq!(acquisitions.load(std::sync::atomic::Ordering::Relaxed), 1);
    let before = calls.lock().unwrap().clone();
    assert!(before.iter().any(|s| s == "resize 200x200"), "{before:?}");
    assert!(!before.iter().any(|s| s == "resize 100x100"), "{before:?}");
    let focus = FocusTarget::Content {
        node,
        appearance: lens,
    };
    assert!(pages.deliver_hosted_ime(
        focus,
        2,
        inker::SessionIme::Preedit {
            text: "試".into(),
            selection: None,
        }
    ));
    // The host opens Find without receiving an OS Disabled event.
    plan[1].1.focused = false;
    pages.sync_hosted(&plan);
    assert!(pages.hosted_ime_target(focus, 2).is_none());
    assert!(calls.lock().unwrap().iter().any(|s| s == "ime Cancel"));
    plan[1].1.focused = true;
    pages.sync_hosted(&plan);
    assert_eq!(pages.hosted_ime_target(focus, 2), Some(node));
}
