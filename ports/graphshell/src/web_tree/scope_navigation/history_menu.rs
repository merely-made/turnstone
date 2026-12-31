//! Project the active reader and the named crossings in the compass trail.
//! Keep the shared compass button, including its ordinary click and hint.
use super::*;
use cambium::{PointerButton, PointerEvent, PointerPhase, ShellControl};
use turnstone::panes::named::history::menu::{self, Direction, Jump, Stop};

struct Press {
    direction: Direction,
    id: i32,
    start: (f32, f32),
    deadline: Option<f64>,
}

type Bounds = (Direction, (f32, f32, f32, f32));

#[derive(Default)]
pub(super) struct HistoryMenu {
    buttons: Cell<[Option<Bounds>; 2]>,
    focused: Cell<Option<Direction>>,
    press: Option<Press>,
    rows: Vec<Stop>,
    selected: usize,
    return_focus: Cell<Option<Direction>>,
}

fn stops(page: &TreePage, direction: Direction) -> Vec<Stop> {
    let forward = direction.forward();
    let Some(pane) = page.forme.as_ref() else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    if let Some(from) = reader_step(page, forward)
        && let Some(mut trail) = pane.current().preferences.trail_for_view(from).cloned()
        && let Some(place) = place(page)
    {
        while let Some(to) = trail.step(forward) {
            pages.push(Stop {
                direction,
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
        direction,
        history_target(page, forward),
        pages,
        |v, jump| {
            matches!(jump, Jump::Reader { to, .. }
            if v.place.level == ScopeLevel::Document && v.place.focus == Some(*to))
        },
        |v| label(page, &v.place),
    )
}

pub(super) fn consumes(page: &TreePage, direction: ScopeDirection) -> bool {
    page.instrument
        .scope
        .history_menu
        .rows
        .first()
        .is_some_and(|row| row.direction.scope() == direction)
}

pub(super) fn due(page: &TreePage) -> Option<Direction> {
    let press = page.instrument.scope.history_menu.press.as_ref()?;
    (now_ms() >= press.deadline?).then_some(press.direction)
}

pub(in crate::web_tree) fn open(page: &mut TreePage, direction: Direction) {
    let rows = stops(page, direction);
    let history = &mut page.instrument.scope.history_menu;
    if let Some(p) = &mut history.press {
        p.deadline = None;
    }
    history.rows = rows;
    history.selected = 0;
    page.instrument.scope.hint = None;
    page.shared.dirty.set(true);
}

fn dismiss(page: &mut TreePage) {
    let history = &mut page.instrument.scope.history_menu;
    if let Some(p) = &mut history.press {
        p.deadline = None;
    }
    history.return_focus.set(
        history
            .rows
            .first()
            .map(|s| s.direction)
            .or_else(|| history.press.as_ref().map(|p| p.direction)),
    );
    history.rows.clear();
    page.shared.dirty.set(true);
}

fn choose(page: &mut TreePage, stop: &Stop) {
    dismiss(page);
    if page.product.as_ref().is_none_or(|p| p.selection_locked())
        || page.forme.as_ref().is_none_or(|p| !p.available())
        || !stops(page, stop.direction).contains(stop)
    {
        return;
    }
    match stop.jump {
        Jump::Layout { distance, .. } => {
            forme::named::traverse(page, stop.direction.forward(), distance)
        },
        Jump::Reader { from, distance, .. } => {
            capture_origin(page);
            page.step_reading_by(from, stop.direction.forward(), distance);
        },
        Jump::Scope => command(page, ScopeCommand::Navigate(stop.direction.scope())),
        Jump::Surface { .. } => {}, // Live engine sessions belong to the native host.
    }
}

fn pointer(page: &mut TreePage, e: PointerEvent) {
    let history = &mut page.instrument.scope.history_menu;
    if e.phase == PointerPhase::Down {
        let Some((direction, _)) =
            history
                .buttons
                .get()
                .into_iter()
                .flatten()
                .find(|(_, (x, y, w, h))| {
                    e.local.0 >= *x && e.local.1 >= *y && e.local.0 < x + w && e.local.1 < y + h
                })
        else {
            return;
        };
        if history_target(page, direction.forward()).is_none() {
            return;
        }
        match e.button {
            PointerButton::Secondary => {
                e.prop.prevent_default();
                e.prop.stop_propagation();
                open(page, direction);
            },
            PointerButton::Primary => {
                page.instrument.scope.history_menu.press = Some(Press {
                    direction,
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
    let Some(press) = history.press.as_mut().filter(|p| p.id == e.pointer_id) else {
        return;
    };
    if e.phase == PointerPhase::Cancel {
        history.press = None;
        return;
    }
    if (e.local.0 - press.start.0).hypot(e.local.1 - press.start.1) > menu::SLOP {
        press.deadline = None;
    }
    if e.phase == PointerPhase::Up {
        let direction = press.direction;
        let due = press.deadline.is_some_and(|t| now_ms() >= t);
        if due || press.deadline.is_none() {
            e.prop.prevent_default();
        }
        history.press = None;
        if due {
            open(page, direction);
        }
    }
}

pub(super) fn source(control: Child) -> Child {
    Box::new(
        on_key(
            on_pointer(el("div", control).attr("class", "history-source"), pointer),
            |p: &mut TreePage, e: cambium::KeyEvent| {
                if let Some(direction) = p.instrument.scope.history_menu.focused.get()
                    && (matches!(e.key, Key::Named(NamedKey::ContextMenu))
                        || e.mods.shift && matches!(e.key, Key::Named(NamedKey::F10)))
                {
                    e.prevent_default();
                    e.stop_propagation();
                    open(p, direction);
                }
            },
        )
        .focusable(false),
    )
}

pub(in crate::web_tree) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    let handle = ctx.runner.dom();
    let dom = handle.borrow();
    let history = &ctx.runner.state().instrument.scope.history_menu;
    let find = |class| {
        taproot::matching_classes(&dom, &Selector::class(class))
            .into_iter()
            .next()
    };
    let root = find("history-source");
    let button = |direction: Direction| {
        let group = *dom.all_with_class(root?, direction.class()).first()?;
        dom.all_with_class(group, "shell-control").first().copied()
    };
    history.focused.set(ctx.runner.focus().and_then(|n| {
        Direction::BOTH
            .into_iter()
            .find(|&direction| button(direction) == Some(n))
    }));
    history.buttons.set(Direction::BOTH.map(|direction| {
        let (x, y, w, h) = ctx.painted_rect(button(direction)?)?;
        let (l, t, ..) = ctx.painted_rect(root?)?;
        Some((direction, (x - l, y - t, w, h)))
    }));
    let focus = if !history.rows.is_empty() {
        find("history-choices").and_then(|root| {
            dom.all_with_class(root, "shell-control")
                .get(history.selected)
                .copied()
        })
    } else {
        history.return_focus.take().and_then(button)
    };
    drop(dom);
    if focus.is_some() && focus != ctx.runner.focus() {
        ctx.runner.set_focus(focus);
        ctx.runner.show_focus();
    }
}

pub(in crate::web_tree) fn key(page: &mut TreePage, key: &Key) -> bool {
    let history = &mut page.instrument.scope.history_menu;
    if matches!(key, Key::Named(NamedKey::Escape))
        && (!history.rows.is_empty()
            || history.press.as_ref().is_some_and(|p| p.deadline.is_some()))
    {
        dismiss(page);
        return true;
    }
    let count = history.rows.len();
    if count == 0 {
        return false;
    }
    match key {
        Key::Named(NamedKey::ArrowDown | NamedKey::Tab) => {
            history.selected = (history.selected + 1) % count
        },
        Key::Named(NamedKey::ArrowUp) => history.selected = (history.selected + count - 1) % count,
        Key::Named(NamedKey::Home) => history.selected = 0,
        Key::Named(NamedKey::End) => history.selected = count - 1,
        Key::Named(NamedKey::Enter | NamedKey::Space) => {
            let row = history.rows[history.selected].clone();
            choose(page, &row);
        },
        _ => return false,
    }
    page.shared.dirty.set(true);
    true
}

pub(in crate::web_tree) fn popup(page: &TreePage) -> Option<Child> {
    let history = &page.instrument.scope.history_menu;
    let heading = history.rows.first()?.direction.heading();
    let rows = history
        .rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, row)| {
            cambium::shell_control(
                row.text(),
                &row.name(),
                ShellControl {
                    pressed: Some(i == history.selected),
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
    let popup=el("div",cambium::shell_popup(heading,rows))
        .attr("class","history-choices")
        .attr("style","position:absolute;left:8px;top:52px;width:360px;max-width:94%;max-height:75%;overflow-y:auto;");
    Some(Box::new(el("div", (shade, popup)).attr(
        "style",
        "position:absolute;left:0;top:0;width:100%;height:100%;z-index:38;",
    )))
}
