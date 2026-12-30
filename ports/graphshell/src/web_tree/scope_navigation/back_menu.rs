//! Project the active reader and the named crossings in the compass trail.
//! Keep the shared compass button, including its ordinary click and hint.
use super::*;
use cambium::{PointerButton, PointerEvent, PointerPhase, ShellControl};
use turnstone::panes::named::history::menu::{self, Jump, Stop};

struct Press {
    id: i32,
    start: (f32, f32),
    deadline: Option<f64>,
}

#[derive(Default)]
pub(super) struct Back {
    rect: Cell<Option<(f32, f32, f32, f32)>>,
    focused: Cell<bool>,
    press: Option<Press>,
    rows: Vec<Stop>,
    selected: usize,
    return_focus: Cell<bool>,
}

fn stops(page: &TreePage) -> Vec<Stop> {
    let Some(pane) = page.forme.as_ref() else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    if let Some(from) = reader_step(page, false)
        && let Some(mut trail) = pane.current().preferences.trail_for_view(from).cloned()
        && let Some(place) = place(page)
    {
        while let Some(to) = trail.step(false) {
            pages.push(Stop {
                title: label(page, &place.reading(place.graph, to)),
                jump: Jump::Reader {
                    from,
                    to,
                    distance: pages.len() + 1,
                },
            });
        }
    }
    menu::rows(
        &page.instrument.scope.navigation,
        &pane.model().preferences.arrangement_crossings,
        history_target(page, false),
        pages,
        |v, jump| matches!(jump, Jump::Reader { to, .. }
            if v.place.level == ScopeLevel::Document && v.place.focus == Some(*to)),
        |v| label(page, &v.place),
    )
}

pub(super) fn shown(page: &TreePage) -> bool {
    !page.instrument.scope.back.rows.is_empty()
}

pub(super) fn due(page: &TreePage) -> bool {
    page.instrument
        .scope
        .back
        .press
        .as_ref()
        .and_then(|p| p.deadline)
        .is_some_and(|t| now_ms() >= t)
}

pub(super) fn open(page: &mut TreePage) {
    let rows = stops(page);
    let back = &mut page.instrument.scope.back;
    if let Some(p) = &mut back.press {
        p.deadline = None;
    }
    back.rows = rows;
    back.selected = 0;
    page.instrument.scope.hint = None;
    page.shared.dirty.set(true);
}

fn dismiss(page: &mut TreePage) {
    let back = &mut page.instrument.scope.back;
    if let Some(p) = &mut back.press {
        p.deadline = None;
    }
    back.rows.clear();
    back.return_focus.set(true);
    page.shared.dirty.set(true);
}

fn choose(page: &mut TreePage, stop: &Stop) {
    dismiss(page);
    if page.product.as_ref().is_none_or(|p| p.selection_locked())
        || page.forme.as_ref().is_none_or(|p| !p.available())
        || !stops(page).contains(stop)
    {
        return;
    }
    match stop.jump {
        Jump::Layout { distance, .. } => forme::named::traverse(page, false, distance),
        Jump::Reader { from, distance, .. } => {
            capture_origin(page);
            page.step_reading_by(from, false, distance);
        },
        Jump::Scope => command(page, ScopeCommand::Navigate(ScopeDirection::Back)),
        Jump::Surface { .. } => {}, // Live engine sessions belong to the native host.
    }
}

fn pointer(page: &mut TreePage, e: PointerEvent) {
    let back = &mut page.instrument.scope.back;
    if e.phase == PointerPhase::Down {
        let Some((x, y, w, h)) = back.rect.get() else {
            return;
        };
        if e.local.0 < x
            || e.local.1 < y
            || e.local.0 >= x + w
            || e.local.1 >= y + h
            || history_target(page, false).is_none()
        {
            return;
        }
        match e.button {
            PointerButton::Secondary => {
                e.prop.prevent_default();
                e.prop.stop_propagation();
                open(page);
            },
            PointerButton::Primary => {
                page.instrument.scope.back.press = Some(Press {
                    id: e.pointer_id,
                    start: e.local,
                    deadline: Some(now_ms() + menu::HOLD_MS as f64),
                });
                e.capture_pointer();
            },
            _ => {},
        }
        return;
    }
    let Some(press) = back.press.as_mut().filter(|p| p.id == e.pointer_id) else {
        return;
    };
    if e.phase == PointerPhase::Cancel {
        back.press = None;
        return;
    }
    if (e.local.0 - press.start.0).hypot(e.local.1 - press.start.1) > menu::SLOP {
        press.deadline = None;
    }
    if e.phase == PointerPhase::Up {
        let due = press.deadline.is_some_and(|t| now_ms() >= t);
        if due || press.deadline.is_none() {
            e.prop.prevent_default();
        }
        back.press = None;
        if due {
            open(page);
        }
    }
}

pub(super) fn source(control: Child) -> Child {
    Box::new(
        on_key(
            on_pointer(el("div", control).attr("class", "back-source"), pointer),
            |p: &mut TreePage, e: cambium::KeyEvent| {
                if p.instrument.scope.back.focused.get()
                    && (matches!(e.key, Key::Named(NamedKey::ContextMenu))
                        || e.mods.shift && matches!(e.key, Key::Named(NamedKey::F10)))
                {
                    e.prevent_default();
                    e.stop_propagation();
                    open(p);
                }
            },
        )
        .focusable(false),
    )
}

pub(in crate::web_tree) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    let handle = ctx.runner.dom();
    let dom = handle.borrow();
    let back = &ctx.runner.state().instrument.scope.back;
    let find = |class| {
        taproot::matching_classes(&dom, &Selector::class(class))
            .into_iter()
            .next()
    };
    let button = find("scope-back")
        .and_then(|root| dom.all_with_class(root, "shell-control").first().copied());
    back.focused
        .set(button.is_some() && button == ctx.runner.focus());
    back.rect.set(button.and_then(|n| {
        let (x, y, w, h) = ctx.painted_rect(n)?;
        let (l, t, ..) = ctx.painted_rect(find("back-source")?)?;
        Some((x - l, y - t, w, h))
    }));
    let focus = if !back.rows.is_empty() {
        find("back-history").and_then(|root| {
            dom.all_with_class(root, "shell-control")
                .get(back.selected)
                .copied()
        })
    } else if back.return_focus.replace(false) {
        button
    } else {
        None
    };
    drop(dom);
    if focus.is_some() && focus != ctx.runner.focus() {
        ctx.runner.set_focus(focus);
        ctx.runner.show_focus();
    }
}

pub(in crate::web_tree) fn key(page: &mut TreePage, key: &Key) -> bool {
    let back = &mut page.instrument.scope.back;
    if matches!(key, Key::Named(NamedKey::Escape))
        && (!back.rows.is_empty() || back.press.as_ref().is_some_and(|p| p.deadline.is_some()))
    {
        dismiss(page);
        return true;
    }
    let count = back.rows.len();
    if count == 0 {
        return false;
    }
    match key {
        Key::Named(NamedKey::ArrowDown | NamedKey::Tab) => {
            back.selected = (back.selected + 1) % count
        },
        Key::Named(NamedKey::ArrowUp) => back.selected = (back.selected + count - 1) % count,
        Key::Named(NamedKey::Home) => back.selected = 0,
        Key::Named(NamedKey::End) => back.selected = count - 1,
        Key::Named(NamedKey::Enter | NamedKey::Space) => {
            let row = back.rows[back.selected].clone();
            choose(page, &row);
        },
        _ => return false,
    }
    page.shared.dirty.set(true);
    true
}

pub(in crate::web_tree) fn popup(page: &TreePage) -> Option<Child> {
    let back = &page.instrument.scope.back;
    if back.rows.is_empty() {
        return None;
    }
    let rows = back
        .rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, row)| {
            cambium::shell_control(
                row.text(),
                &row.name(),
                ShellControl {
                    pressed: Some(i == back.selected),
                    ..Default::default()
                },
                move |p: &mut TreePage, _| choose(p, &row),
            )
        })
        .collect();
    let shade = cambium::on_click(
        el("div", ()).attr(
            "style",
            "position:absolute;left:0;top:0;width:100%;height:100%;",
        ),
        |p: &mut TreePage, _| dismiss(p),
    );
    let popup=el("div",cambium::shell_popup("Back history",rows))
        .attr("class","back-history")
        .attr("style","position:absolute;left:8px;top:52px;width:360px;max-width:94%;max-height:75%;overflow-y:auto;");
    Some(Box::new(el("div", (shade, popup)).attr(
        "style",
        "position:absolute;left:0;top:0;width:100%;height:100%;z-index:38;",
    )))
}
