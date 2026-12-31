use super::*;
use cambium::{PointerButton, PointerEvent, PointerPhase};
type Rect = (f32, f32, f32, f32);
#[derive(Default)]
pub(super) struct Drag {
    bounds: RefCell<Vec<(String, bool, Rect)>>,
    from: Option<(i32, (f32, f32), String, u64, bool)>,
}
fn hit(d: &Drag, grip: bool, (x, y): (f32, f32)) -> Option<String> {
    d.bounds
        .borrow()
        .iter()
        .find(|(_, is_grip, (l, t, w, h))| {
            grip == *is_grip && x >= *l && y >= *t && x < l + w && y < t + h
        })
        .map(|(id, ..)| id.clone())
}
pub(super) fn cancel(p: &mut TreePage) -> bool {
    p.personal.drag.from.take().is_some()
}
fn pointer(p: &mut TreePage, e: PointerEvent) {
    let drag = &mut p.personal.drag;
    match e.phase {
        PointerPhase::Down if e.button == PointerButton::Primary => {
            if let Some(id) = hit(drag, true, e.local) {
                drag.from = Some((
                    e.pointer_id,
                    e.local,
                    id,
                    p.bench.personal.library().revision,
                    false,
                ));
                e.capture_pointer();
            }
        },
        PointerPhase::Cancel => drag.from = None,
        PointerPhase::Move | PointerPhase::Up => {
            let Some((id, start, _, _, moved)) = &mut drag.from else {
                return;
            };
            if *id != e.pointer_id {
                return;
            }
            *moved |= (e.local.0 - start.0).hypot(e.local.1 - start.1) >= 5.;
            if !*moved {
                if e.phase == PointerPhase::Up {
                    drag.from = None;
                }
                return;
            }
            e.prop.prevent_default();
            if e.phase == PointerPhase::Up {
                let Some((_, _, source, revision, _)) = drag.from.take() else {
                    return;
                };
                if let Some(to) = hit(drag, false, e.local)
                    && p.bench.personal.library().revision == revision
                {
                    p.bench.target = to;
                    p.bench.add(source);
                }
            }
        },
        _ => {},
    }
}
pub(super) fn wrap(parts: Vec<Child>) -> Child {
    Box::new(on_pointer(
        el("aside", parts)
            .attr(
                "class",
                "tree-tools workspace-controls personal-settings settings-scroll",
            )
            .attr("aria-label", "Settings"),
        pointer,
    ))
}
pub(super) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    let p = ctx.runner.state();
    if !p.bench.active() || p.bench.buttons.is_some() {
        p.personal.drag.bounds.borrow_mut().clear();
        if p.bench.focused.is_some() {
            ctx.runner.update(|p| p.bench.focused = None);
        }
        return;
    }
    let handle = ctx.runner.dom();
    let dom = handle.borrow();
    let attr = |node, name: &'static str| {
        dom.attribute(node, &Namespace::default(), &LocalName::from(name))
            .map(str::to_owned)
    };
    let focused = std::iter::successors(ctx.runner.focus(), |n| dom.parent(*n))
        .find_map(|n| attr(n, "data-setting-instance"));
    let mut bounds = vec![];
    for root in taproot::matching_classes(&dom, &Selector::class("settings-scroll")) {
        let Some((x, y, ..)) = ctx.painted_rect(root) else {
            continue;
        };
        for n in dom.all_with_class(root, "personal-action") {
            if let Some((l, t, w, h)) = ctx.painted_rect(n) {
                for (name, grip) in [("data-panel", false), ("data-grip", true)] {
                    if let Some(id) = attr(n, name) {
                        bounds.push((id, grip, (l - x, t - y, w, h)))
                    }
                }
            }
        }
    }
    drop(dom);
    *ctx.runner.state().personal.drag.bounds.borrow_mut() = bounds;
    if ctx.runner.state().bench.focused != focused {
        ctx.runner.update(move |p| p.bench.focused = focused);
    }
}
