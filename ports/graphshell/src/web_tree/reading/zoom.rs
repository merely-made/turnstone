//! Commands and gestures address a showing, not the canvas or the browser window.
use super::*;
use cambium::{PointerButton, PointerEvent, PointerPhase, button};
use turnstone::controls::page_zoom::{PAGE_ZOOM_LADDER as STOPS, next_page_zoom};

pub(in crate::web_tree) fn commands()->[(&'static str,&'static str);4]{
    ["page:zoom-in","page:zoom-out","page:zoom-reset","pane:zoom-dial"].map(|id|{
        (id,turnstone::controls::operations::definition(id).expect("zoom command").label.as_str())
    })
}
pub(in crate::web_tree) fn handles(id: &str) -> bool {
    commands().iter().any(|c| c.0 == id)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::web_tree) struct Showing {
    pub access: Uuid,
    pub document: Uuid,
    pub key: u64,
    pub instance: u64,
}
impl Showing {
    pub(in crate::web_tree) fn get(page: &TreePage, access: Uuid) -> Option<Self> {
        page.reading_graph()?;
        let pane = page.forme.as_ref()?;
        if !pane.reading_visible() || !pane.current().members().contains(&access) {
            return None;
        }
        let document = forme::document(page, access);
        let read = page.shared.reading.borrow();
        let b = read.bindings.get(&access)?;
        let slot = b.slot.borrow();
        if !slot.is_visible() || read.part_document(access) != document {
            return None;
        }
        let instance = slot.session_identity()?.instance_id;
        Some(Self {
            access,
            document,
            key: b.key,
            instance,
        })
    }
    pub(in crate::web_tree) fn current(page: &TreePage) -> Option<Self> {
        let access = page.forme.as_ref()?.current().preferences.focused_reading?;
        Self::get(page, access)
    }
    pub(in crate::web_tree) fn subject(self) -> String {
        format!("{}/{}", self.document, self.access)
    }
    pub(in crate::web_tree) fn slot(self, page: &TreePage) -> Option<Rc<RefCell<ContentSlot>>> {
        (Self::get(page, self.access)? == self).then(|| {
            page.shared.reading.borrow().bindings[&self.access]
                .slot
                .clone()
        })
    }
    pub(in crate::web_tree) fn scale(self, page: &TreePage) -> Option<f32> {
        Some(self.slot(page)?.borrow().page_zoom())
    }
}

#[derive(Default)]
pub(in crate::web_tree) struct Dial {
    open: Option<Showing>,
    drag: Option<Drag>,
}
struct Drag {
    id: i32,
    showing: Showing,
    size: (f32, f32),
    start: f32,
    step: usize,
}
pub(in crate::web_tree) fn cancel(page: &mut TreePage) -> bool {
    page.personal.dial.drag.take().is_some() || page.personal.dial.open.take().is_some()
}
pub(in crate::web_tree) fn set(page: &mut TreePage, target: Showing, z: f32) -> Result<(), String> {
    let slot = target
        .slot(page)
        .ok_or("Page changed. Choose the current showing.")?;
    slot.borrow_mut().set_page_zoom(z)?;
    page.shared.dirty.set(true);
    Ok(())
}
pub(in crate::web_tree) fn run(
    page: &mut TreePage,
    id: &str,
    target: Option<Showing>,
) -> Result<(), String> {
    let target = target.ok_or("Show a page in Read to use page zoom")?;
    let z = target.scale(page).ok_or("Page unavailable")?;
    page.personal.dial.drag = None;
    let next = match id {
        "page:zoom-in" => next_page_zoom(z, true),
        "page:zoom-out" => next_page_zoom(z, false),
        "page:zoom-reset" => Some(1.),
        "pane:zoom-dial" => {
            page.personal.dial.open = Some(target);
            page.shared.dirty.set(true);
            return Ok(());
        },
        _ => return Err("Unknown zoom command".into()),
    };
    set(page, target, next.ok_or("Page zoom limit reached")?)
}
fn percent(z: f32) -> String {
    format!("{:.0}%", z * 100.)
}
fn rung((x, y): (f32, f32)) -> usize {
    let deg = (x - 52.).atan2(52. - y).to_degrees().clamp(-135., 135.);
    ((deg + 135.) * (STOPS.len() - 1) as f32 / 270.).round() as usize
}
fn pointer(page: &mut TreePage, target: Showing, e: PointerEvent) {
    let Some(z) = target.scale(page) else { return };
    let dial = &mut page.personal.dial;
    if e.phase == PointerPhase::Down && e.button == PointerButton::Primary && dial.drag.is_none() {
        e.capture_pointer();
        dial.drag = Some(Drag {
            id: e.pointer_id,
            showing: target,
            size: (page.size.0 as f32, page.size.1 as f32),
            start: z,
            step: rung(e.local),
        });
    } else if let Some(d) = &mut dial.drag
        && d.id == e.pointer_id
    {
        let invalid = d.showing != target
            || d.start != z
            || d.size != (page.size.0 as f32, page.size.1 as f32);
        if invalid || e.phase == PointerPhase::Cancel {
            dial.drag = None;
        } else if e.phase == PointerPhase::Up {
            dial.drag = None;
            let _ = set(page, target, STOPS[rung(e.local)]);
        } else {
            d.step = rung(e.local)
        }
    } else {
        return;
    }
    e.prop.stop_propagation();
    e.prop.prevent_default();
    page.shared.dirty.set(true);
}

fn key(page: &mut TreePage, target: Showing, e: cambium::KeyEvent) {
    let ask = match e.key {
        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) => "page:zoom-in",
        Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) => "page:zoom-out",
        Key::Named(NamedKey::Home) => "home",
        Key::Named(NamedKey::End) => "end",
        _ => return,
    };
    e.stop_propagation();
    e.prevent_default();
    if page.personal.dial.drag.is_some() {
        return;
    }
    let _ = match ask {
        "home" => set(page, target, STOPS[0]),
        "end" => set(page, target, STOPS[STOPS.len() - 1]),
        _ => run(page, ask, Some(target)),
    };
}

pub(in crate::web_tree) fn panel(page: &TreePage) -> Option<Child> {
    let target = page.personal.dial.open?;
    Some(face(page, target, true))
}

/// The workspace owns placement, title, transfer and closing. The dial
/// follows the focused reading, even while the dial itself has focus.
pub(in crate::web_tree) fn docked(page: &TreePage) -> Child {
    match Showing::current(page) {
        Some(target) => face(page, target, false),
        None => Box::new(el(
            "p",
            "Show a page in Read beside this dial to adjust its zoom.",
        )),
    }
}

fn face(page: &TreePage, target: Showing, floating: bool) -> Child {
    let close = button("Close zoom dial", |p: &mut TreePage, _| {
        p.personal.dial = Dial::default();
        p.shared.dirty.set(true)
    });
    let mut row: Vec<Child> = vec![];
    if let Some(z) = target.scale(page) {
        let preview = page
            .personal
            .dial
            .drag
            .as_ref()
            .filter(|d| d.showing == target)
            .map(|d| STOPS[d.step]);
        let shown = preview.unwrap_or(z);
        let mut ticks: Vec<Child> = vec![];
        for (i, &stop) in STOPS.iter().enumerate() {
            let angle = (-135. + 270. * i as f32 / (STOPS.len() - 1) as f32).to_radians();
            let (d, c) = if stop == shown {
                (10., "#efc56e")
            } else {
                (4., "#7b98a7")
            };
            let x = 52. + 42. * angle.sin() - d / 2.;
            let y = 52. - 42. * angle.cos() - d / 2.;
            let style = format!(
                "pointer-events:none;position:absolute;left:{x}px;top:{y}px;width:{d}px;height:{d}px;border-radius:50%;background-color:{c}"
            );
            ticks.push(Box::new(el("span", "").attr("style", style)));
        }
        ticks.push(Box::new(
            el("span", percent(shown)).attr("style", "pointer-events:none"),
        ));
        let Some(slot) = target.slot(page) else {
            return Box::new(el("p", "Page unavailable"));
        };
        let request = slot.borrow().requested_zoom_percent();
        let applied = if request == (100. * z).round() as u16 {
            format!("{} applied", percent(z))
        } else {
            format!("{request}% requested · {} applied", percent(z))
        };
        let face = el("div", ticks)
            .attr("role", "slider")
            .attr("aria-label", "Page zoom")
            .attr("aria-valuemin", "25")
            .attr("aria-valuemax", "500")
            .attr("aria-valuenow", format!("{:.0}", z * 100.))
            .attr("aria-valuetext", applied.clone())
            .attr("tabindex", "0")
            .attr("style","position:relative;display:flex;align-items:center;justify-content:center;width:104px;height:104px;flex-shrink:0;border-radius:52px;background-color:#172e3c");
        row.push(Box::new(on_key(
            on_pointer(face, move |p: &mut TreePage, e| pointer(p, target, e)),
            move |p: &mut TreePage, e| key(p, target, e),
        )));
        let title = slot.borrow().source().title.clone();
        let text = preview.map_or_else(
            || applied.clone(),
            |v| format!("{} on release · {applied}", percent(v)),
        );
        row.push(Box::new(
            el("span", format!("{title} · {text}")).attr("role", "status"),
        ));
        for (id, label) in commands().iter().take(3).copied() {
            row.push(Box::new(button(label, move |p: &mut TreePage, _| {
                let _ = run(p, id, Some(target));
            })));
        }
    } else {
        row.push(Box::new(el(
            "span",
            "Page no longer visible · reopen the dial on a page",
        )))
    }
    if floating {
        use crate::controls::places::{DIAL, Role};
        use turnstone::panes::ActivityPlacement;
        if page
            .product
            .as_ref()
            .and_then(|p| p.project.as_ref())
            .is_some_and(|app| app.available(DIAL))
        {
            for (label, placement) in [
                ("Dock beside", ActivityPlacement::Beside),
                ("Dial in new window", ActivityPlacement::Window),
            ] {
                row.push(Box::new(button(label, move |page: &mut TreePage, _| {
                    page.personal.dial = Dial::default();
                    stage::place_view(page, Role::Builtin(DIAL), placement.clone());
                })));
            }
        }
        row.push(Box::new(close));
    }
    Box::new(
        el("section", row)
            .attr(
                "class",
                if floating {
                    "reader-zoom"
                } else {
                    "reader-zoom docked"
                },
            )
            .attr("aria-label", "Zoom dial"),
    )
}

/// Capture the request, not its clamped readback. Leave a closed or not
/// yet reloaded showing's request alone until that showing is live again.
pub(super) fn requests(page: &TreePage) -> BTreeMap<Uuid, (Uuid, u16)> {
    let Some(pane) = &page.forme else {
        return Default::default();
    };
    let model = pane.model();
    let mut requests = model.preferences.page_zooms.clone();
    for (&access, binding) in &page.shared.reading.borrow().bindings {
        if !binding.zoom_initialized {
            continue;
        }
        let slot = binding.slot.borrow();
        let percent = slot.requested_zoom_percent();
        if percent == 100 {
            requests.remove(&access);
        } else {
            requests.insert(access, (model.document_for_view(access), percent));
        }
    }
    requests
}

pub(super) fn changed(page: &TreePage) -> bool {
    let Some(pane) = &page.forme else {
        return false;
    };
    let model = pane.model();
    page.shared
        .reading
        .borrow()
        .bindings
        .iter()
        .any(|(&access, binding)| {
            if !binding.zoom_initialized {
                return false;
            }
            let percent = binding.slot.borrow().requested_zoom_percent();
            let next = (percent != 100).then(|| (model.document_for_view(access), percent));
            model.preferences.page_zooms.get(&access).copied() != next
        })
}
