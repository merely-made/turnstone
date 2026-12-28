use std::collections::HashSet;

use cambium_genet_web_host::{WHEEL_LINE_PX, WHEEL_PAGE_PX, wheel_delta_from_dom};
use cartography::canvas::gestures::{
    Fingers, TouchUse, WheelMode, WheelUse, touch_use, two_finger, wheel_use, wheel_zoom,
};
use web_sys::{AddEventListenerOptions, PointerEvent, TouchEvent, TouchList};

use super::*;

pub(super) type Rect = graphshell::retained_policy::Rect;

pub(super) fn requested_wheel(root: &Element) -> Result<WheelMode, String> {
    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|query| web_sys::UrlSearchParams::new_with_str(&query).ok())
        .and_then(|params| params.get("wheel"));
    query
        .or_else(|| root.get_attribute("data-wheel-mode"))
        .map(|value| WheelMode::parse(&value))
        .unwrap_or(Ok(WheelMode::default()))
}

#[derive(Default)]
pub(super) struct Gestures {
    right: Option<i32>,
    #[cfg(feature = "remote")]
    board_pointers: HashSet<i32>,
    pub(super) graph: Option<Rect>,
    pub(super) graph_in_viewport: bool,
    pub(super) overlays: Vec<Rect>,
    touches: Vec<i32>,
    withheld: HashSet<i32>,
    host_touch: Option<i32>,
    two: Option<Fingers>,
    pub(super) last_wheel: Option<WheelUse>,
    pub(super) last_touch: Option<TouchUse>,
    pub(super) probe: String,
    pub(super) ui_zoom: Option<Rc<dyn Fn() -> f32>>,
}

pub(super) struct HostHandle {
    pub(super) ui_zoom: Rc<dyn Fn() -> f32>,
    pub(super) release: Box<dyn Fn()>,
    pub(super) window: WebWindow,
}

pub(super) fn reduced_motion(root: &Element) -> bool {
    match root.get_attribute("data-reduced-motion").as_deref() {
        Some("true") => return true,
        Some("false") => return false,
        _ => {},
    }
    let motion = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("motion"));
    match motion.as_deref() {
        Some("normal") => return false,
        Some("reduced") => return true,
        _ => {},
    }
    web_sys::window()
        .and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok())
        .flatten()
        .is_some_and(|query| query.matches())
}

pub(super) fn layout_rects(ctx: &AppCtx<'_, TreePage, Logic, Child>) -> (Option<Rect>, Vec<Rect>) {
    let first = |class: &str| {
        let dom = ctx.runner.dom();
        let dom = dom.borrow();
        taproot::matching_classes(&dom, &Selector::class(class))
            .into_iter()
            .next()
    };
    let graph = first("tree-canvas").and_then(|leaf| ctx.painted_rect(leaf));
    let overlays = graphshell::retained_policy::painted_overlays(|class| {
        let dom = ctx.runner.dom();
        let dom = dom.borrow();
        taproot::matching_classes(&dom, &Selector::class(class))
            .into_iter()
            .filter_map(|node| ctx.painted_rect(node))
            .collect::<Vec<_>>()
    });
    (graph, overlays)
}

struct Listeners {
    shared: Rc<Shared>,
    canvas: HtmlCanvasElement,
    host: HostHandle,
}

impl Listeners {
    fn graph_point(&self, client_x: i32, client_y: i32) -> Option<(f32, f32)> {
        let rect = self.canvas.get_bounding_client_rect();
        let zoom = (self.host.ui_zoom)();
        let at = (
            (client_x as f64 - rect.x()) as f32 / zoom,
            (client_y as f64 - rect.y()) as f32 / zoom,
        );
        let gestures = self.shared.gestures.borrow();
        graphshell::retained_policy::graph_point(gestures.graph, &gestures.overlays, at)
    }

    fn redraw(&self) {
        self.shared.dirty.set(true);
        self.host.window.request_redraw();
    }

    fn on_node(&self, at: (f32, f32)) -> bool {
        self.shared
            .canvas
            .borrow()
            .node_at_screen(at.0, at.1)
            .is_some()
    }

    fn fingers(&self, touches: &TouchList) -> Option<Fingers> {
        let point = |index| {
            let touch = touches.get(index)?;
            self.graph_point(touch.client_x(), touch.client_y())
        };
        Some([point(0)?, point(1)?])
    }

    fn wheel(&self, event: web_sys::WheelEvent) {
        let Some(at) = self.graph_point(event.client_x(), event.client_y()) else {
            let rect = self.canvas.get_bounding_client_rect();
            let zoom = (self.host.ui_zoom)();
            let at = (
                (event.client_x() as f64 - rect.x()) as f32 / zoom,
                (event.client_y() as f64 - rect.y()) as f32 / zoom,
            );
            let gestures = self.shared.gestures.borrow();
            if gestures.graph.is_some()
                && !gestures
                    .overlays
                    .iter()
                    .any(|rect| graphshell::retained_policy::contains_point(*rect, at))
            {
                event.stop_propagation();
            }
            return;
        };
        let wheel = wheel_use(
            self.shared.wheel_mode.get(),
            event.ctrl_key(),
            event.meta_key(),
        );
        self.shared.gestures.borrow_mut().last_wheel = Some(wheel);
        event.stop_propagation();
        if wheel == WheelUse::Page {
            return;
        }
        event.prevent_default();
        if self.shared.selection_locked() {
            return;
        }
        let (dx, dy) = wheel_delta_from_dom(&event, WHEEL_LINE_PX, WHEEL_PAGE_PX);
        #[cfg(feature = "remote")]
        if self.shared.remote_is_shown() {
            if self
                .shared
                .board_wheel(at, (dx, dy), wheel == WheelUse::Zoom)
            {
                self.redraw();
            }
            return;
        }
        #[cfg(feature = "product")]
        if self.shared.parts.borrow_mut().scroll_selection(super::document_parts::PANE, dy) {
            self.redraw();
            return;
        }
        let mut canvas = self.shared.canvas.borrow_mut();
        if wheel == WheelUse::Zoom {
            wheel_zoom(&mut *canvas, at, dy);
        } else {
            canvas.set_ctrl(false);
            canvas.wheel(dx, dy);
        }
        drop(canvas);
        self.redraw();
    }

    #[cfg(feature = "remote")]
    fn board_pointer(&self, event: &PointerEvent) -> bool {
        use scenery::{Button, Input, Modifiers, PointerKind};
        let id = event.pointer_id();
        let pointer = id as u64;
        let down = event.type_() == "pointerdown";
        let ends = matches!(
            event.type_().as_str(),
            "pointerup" | "pointercancel" | "lostpointercapture"
        );
        let active = self.shared.gestures.borrow().board_pointers.contains(&id);
        if !down && !active {
            return false;
        }
        if down && !self.shared.remote_is_shown() {
            return false;
        }
        let local = if down {
            self.graph_point(event.client_x(), event.client_y())
        } else {
            // A captured drag can leave the visible graph, including across an overlay.
            let rect = self.canvas.get_bounding_client_rect();
            let zoom = (self.host.ui_zoom)();
            self.shared.gestures.borrow().graph.map(|g| {
                (
                    (event.client_x() as f64 - rect.x()) as f32 / zoom - g.0,
                    (event.client_y() as f64 - rect.y()) as f32 / zoom - g.1,
                )
            })
        };
        if down && local.is_none() {
            return false;
        }
        let held = Modifiers {
            shift: event.shift_key(),
            alt: event.alt_key(),
            ctrl: event.ctrl_key(),
            meta: event.meta_key(),
        };
        let time = event.time_stamp() as u64;
        let at = local.map(|(x, y)| sceno::Vec2::new(x, y));
        let input = match (event.type_().as_str(), at) {
            ("pointerdown", Some(at)) => {
                let button = match event.button() {
                    0 => Button::Left,
                    1 => Button::Middle,
                    2 => Button::Right,
                    _ => return false,
                };
                let kind = match event.pointer_type().as_str() {
                    "pen" => PointerKind::Pen,
                    "touch" => PointerKind::Touch,
                    _ => PointerKind::Mouse,
                };
                self.shared.gestures.borrow_mut().board_pointers.insert(id);
                // This capture listener consumes the press before Cambium sees
                // it. Give both the browser and the graph key handler focus.
                if !self.shared.selection_locked() {
                    let _ = self.canvas.focus();
                    *self.shared.command_request.borrow_mut() = Some(commands::Request::BoardFocus);
                    self.redraw();
                }
                if let Some(target) = event.target().and_then(|e| e.dyn_into::<Element>().ok()) {
                    target.set_pointer_capture(id).ok();
                }
                Input::Down {
                    pointer,
                    kind,
                    button,
                    at,
                    held,
                    time,
                }
            },
            ("pointermove", Some(at)) => Input::Move { pointer, at, held },
            ("pointerup", Some(at)) => Input::Up {
                pointer,
                at,
                held,
                time,
            },
            _ => Input::Cancel { pointer },
        };
        event.stop_propagation();
        if event.cancelable() {
            event.prevent_default();
        }
        if ends || local.is_none() {
            self.shared.gestures.borrow_mut().board_pointers.remove(&id);
        }
        if self.shared.board_input(input) {
            self.redraw();
        }
        true
    }

    fn pointer_down(&self, event: PointerEvent) {
        #[cfg(feature = "remote")]
        if self.board_pointer(&event) || self.shared.remote_is_shown() {
            return;
        }
        #[cfg(feature = "product")]
        if self.shared.parts.borrow().reading_selection(super::document_parts::PANE) {
            return;
        }
        if event.pointer_type() != "touch" {
            if event.button() == 2
                && let Some(at) = self.graph_point(event.client_x(), event.client_y())
            {
                event.stop_propagation();
                event.prevent_default();
                if self.shared.selection_locked() || self.shared.remote_is_shown() {
                    return;
                }
                let mut canvas = self.shared.canvas.borrow_mut();
                canvas.set_ctrl(event.ctrl_key());
                canvas.set_shift(event.shift_key());
                canvas.set_alt(event.alt_key());
                canvas.pointer_down(cartography::canvas::PointerButton::Right, at.0, at.1);
                canvas.set_ctrl(false);
                canvas.set_shift(false);
                canvas.set_alt(false);
                drop(canvas);
                self.shared.gestures.borrow_mut().right = Some(event.pointer_id());
                self.canvas.set_pointer_capture(event.pointer_id()).ok();
                self.redraw();
            }
            return;
        }
        let Some(at) = self.graph_point(event.client_x(), event.client_y()) else {
            return;
        };
        let id = event.pointer_id();
        let on_node = self.on_node(at);
        let mut gestures = self.shared.gestures.borrow_mut();
        gestures.touches.push(id);
        let touch = touch_use(gestures.touches.len(), on_node);
        if touch == TouchUse::Drag && gestures.two.is_none() {
            gestures.host_touch = Some(id);
        } else {
            gestures.withheld.insert(id);
            event.stop_propagation();
        }
    }

    fn pointer_other(&self, event: PointerEvent, ends: bool) {
        #[cfg(feature = "remote")]
        if self.board_pointer(&event) {
            return;
        }
        let id = event.pointer_id();
        if self.shared.gestures.borrow().right == Some(id) {
            event.stop_propagation();
            event.prevent_default();
            let rect = self.canvas.get_bounding_client_rect();
            let zoom = (self.host.ui_zoom)();
            let graph = self.shared.gestures.borrow().graph;
            let cancelled = event.type_() == "pointercancel"
                || self.shared.selection_locked()
                || self.shared.remote_is_shown();
            if cancelled || (ends && graph.is_none()) {
                self.shared.canvas.borrow_mut().pointer_cancel();
            } else if let Some(graph) = graph {
                let at = (
                    (event.client_x() as f64 - rect.x()) as f32 / zoom - graph.0,
                    (event.client_y() as f64 - rect.y()) as f32 / zoom - graph.1,
                );
                let mut canvas = self.shared.canvas.borrow_mut();
                canvas.set_ctrl(event.ctrl_key());
                canvas.set_shift(event.shift_key());
                canvas.set_alt(event.alt_key());
                if ends {
                    canvas.pointer_up(cartography::canvas::PointerButton::Right, at.0, at.1);
                    let request = canvas.take_context_request();
                    *self.shared.command_request.borrow_mut() =
                        Some(match request.filter(|_| event.type_() == "pointerup") {
                            Some(request) => commands::Request::Context {
                                at: (graph.0 + at.0, graph.1 + at.1),
                                node: request.node,
                            },
                            None => commands::Request::Selection,
                        });
                } else {
                    canvas.cursor_moved(at.0, at.1);
                }
                canvas.set_ctrl(false);
                canvas.set_shift(false);
                canvas.set_alt(false);
            }
            if ends || cancelled {
                self.shared.gestures.borrow_mut().right = None;
                self.canvas.release_pointer_capture(id).ok();
            }
            self.redraw();
            return;
        }
        let release = {
            let mut gestures = self.shared.gestures.borrow_mut();
            if gestures.withheld.contains(&id) {
                event.stop_propagation();
            }
            if !ends {
                return;
            }
            gestures.withheld.remove(&id);
            gestures.touches.retain(|touch| *touch != id);
            let hosts = gestures.host_touch == Some(id);
            if hosts {
                gestures.host_touch = None;
            }
            hosts && event.type_() == "pointercancel"
        };
        if release {
            (self.host.release)();
            self.redraw();
        }
    }

    fn touch_start(&self, event: TouchEvent) {
        #[cfg(feature = "remote")]
        if self.shared.remote_is_shown() {
            if !self.shared.gestures.borrow().board_pointers.is_empty() && event.cancelable() {
                event.prevent_default();
            }
            return;
        }
        #[cfg(feature = "product")]
        if self.shared.parts.borrow().reading_selection(super::document_parts::PANE) {
            return;
        }
        let touches = event.touches();
        if touches.length() >= 2 {
            let Some(fingers) = self.fingers(&touches) else {
                return;
            };
            event.prevent_default();
            let host_touch = {
                let mut gestures = self.shared.gestures.borrow_mut();
                gestures.two = Some(fingers);
                gestures.last_touch = Some(TouchUse::TwoFinger);
                let touches = gestures.touches.clone();
                gestures.withheld.extend(touches);
                gestures.host_touch.take()
            };
            if host_touch.is_some() {
                (self.host.release)();
                self.redraw();
            }
            return;
        }
        let Some(touch) = touches.get(0) else {
            return;
        };
        let Some(at) = self.graph_point(touch.client_x(), touch.client_y()) else {
            return;
        };
        let touch = touch_use(1, self.on_node(at));
        self.shared.gestures.borrow_mut().last_touch = Some(touch);
        if touch == TouchUse::Drag {
            event.prevent_default();
        }
    }

    fn touch_move(&self, event: TouchEvent) {
        #[cfg(feature = "remote")]
        if self.shared.remote_is_shown() {
            if !self.shared.gestures.borrow().board_pointers.is_empty() && event.cancelable() {
                event.prevent_default();
            }
            return;
        }
        let Some(from) = self.shared.gestures.borrow().two else {
            return;
        };
        if event.cancelable() {
            event.prevent_default();
        }
        let Some(to) = self.fingers(&event.touches()) else {
            return;
        };
        two_finger(&mut *self.shared.canvas.borrow_mut(), from, to);
        self.shared.gestures.borrow_mut().two = Some(to);
        self.redraw();
    }

    fn touch_end(&self, event: TouchEvent) {
        #[cfg(feature = "remote")]
        if self.shared.remote_is_shown() {
            if !self.shared.gestures.borrow().board_pointers.is_empty() && event.cancelable() {
                event.prevent_default();
            }
            return;
        }
        if event.touches().length() < 2 {
            self.shared.gestures.borrow_mut().two = None;
        }
    }
}

pub(super) struct GestureOwner {
    root: Element,
    shared: Rc<Shared>,
    alive: Rc<Cell<bool>>,
    listeners: Vec<(&'static str, wasm_bindgen::JsValue, Box<dyn std::any::Any>)>,
}
impl Drop for GestureOwner {
    fn drop(&mut self) {
        self.alive.set(false);
        self.shared.gestures.borrow_mut().ui_zoom.take();
        for (name, callback, _) in &self.listeners {
            let _ = self.root.remove_event_listener_with_callback_and_bool(
                name,
                callback.unchecked_ref(),
                true,
            );
        }
        let listeners = std::mem::take(&mut self.listeners);
        wasm_bindgen_futures::spawn_local(async move {
            drop(listeners);
        });
    }
}

pub(super) fn install(
    root: &Element,
    canvas: HtmlCanvasElement,
    shared: Rc<Shared>,
    host: HostHandle,
) -> Result<GestureOwner, String> {
    let alive = Rc::new(Cell::new(true));
    let mut owner = GestureOwner {
        root: root.clone(),
        shared: shared.clone(),
        alive: alive.clone(),
        listeners: Vec::new(),
    };
    shared.gestures.borrow_mut().ui_zoom = Some(host.ui_zoom.clone());
    let listeners = Rc::new(Listeners {
        shared,
        canvas,
        host,
    });
    let options = AddEventListenerOptions::new();
    options.set_capture(true);
    options.set_passive(false);
    macro_rules! listen {
        ($name:literal, $ty:ty, $handler:expr) => {{
            let listeners = listeners.clone();
            let handler: fn(&Listeners, $ty) = $handler;
            let alive = alive.clone();
            let closure = Closure::<dyn FnMut($ty)>::new(move |event: $ty| {
                if !alive.get() {
                    return;
                }
                let in_viewport = event
                    .target()
                    .and_then(|target| target.dyn_into::<Element>().ok())
                    .is_some_and(|node| node.has_attribute("data-turnstone-viewport"));
                if listeners.shared.gestures.borrow().graph_in_viewport != in_viewport {
                    return;
                }
                super::lane::overlay_observation::before_event(&listeners.shared, event.as_ref());
                handler(&listeners, event);
            });
            root.add_event_listener_with_callback_and_add_event_listener_options(
                $name,
                closure.as_ref().unchecked_ref(),
                &options,
            )
            .map_err(|_| concat!("could not listen for ", $name).to_string())?;
            owner
                .listeners
                .push(($name, closure.as_ref().clone(), Box::new(closure)));
        }};
    }
    listen!("wheel", web_sys::WheelEvent, |l, e| l.wheel(e));
    listen!("pointerdown", PointerEvent, |l, e| l.pointer_down(e));
    listen!("pointermove", PointerEvent, |l, e| l
        .pointer_other(e, false));
    listen!("pointerup", PointerEvent, |l, e| l.pointer_other(e, true));
    listen!("pointercancel", PointerEvent, |l, e| l
        .pointer_other(e, true));
    #[cfg(feature = "remote")]
    listen!("lostpointercapture", PointerEvent, |l, e| {
        l.board_pointer(&e);
    });
    listen!("contextmenu", web_sys::MouseEvent, |l, e| {
        if l.graph_point(e.client_x(), e.client_y()).is_some() {
            e.prevent_default();
            e.stop_propagation();
        }
    });
    listen!("touchstart", TouchEvent, |l, e| l.touch_start(e));
    listen!("touchmove", TouchEvent, |l, e| l.touch_move(e));
    listen!("touchend", TouchEvent, |l, e| l.touch_end(e));
    listen!("touchcancel", TouchEvent, |l, e| l.touch_end(e));
    Ok(owner)
}
