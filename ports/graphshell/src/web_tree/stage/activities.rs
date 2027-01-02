use super::*;
use crate::controls::places::Role;
use cambium::{PointerButton, PointerEvent, PointerPhase};
use panes::ActivityPlacement as Place;
use workbench::DropTarget;

type Rect = (f32, f32, f32, f32);
#[derive(Default)]
pub(super) struct Interaction {
    menu: Option<(Role, usize)>,
    press: Option<(i32, (f32, f32), bool)>,
    cue: Option<Rect>,
    targets: RefCell<Vec<(Rect, DropTarget)>>,
}

pub(super) fn place(page: &mut TreePage, role: Role, placement: Place) {
    let Some(project) = page.product.as_ref().and_then(|p| p.project.as_ref()) else {
        return;
    };
    if role == Role::Builtin(crate::controls::places::DIAL) && !project.available(&role.key()) {
        return;
    }
    if !panes::activity_entries(project)
        .iter()
        .any(|e| matches!(e.command, RailCommand::Pane(id) if role==Role::Builtin(id)))
        && !(crate::controls::places::admitted(project)
            && page.bench.personal.library().title(role).is_some())
    {
        return;
    }
    let Some(pane) = &mut page.forme else { return };
    pane.stage.activities.menu = None;
    let window = matches!(placement, Place::Window | Place::Drop(DropTarget::Outside));
    // Give the secondary presenter its own station. Its owner keeps that
    // station until the transfer is acknowledged and on return (D71/D75).
    let destination = if window { Place::Beside } else { placement };
    match pane
        .stage
        .record
        .activity(&role.key(), pane.stage.owner, destination)
    {
        Ok(id) => {
            if let Some(title) = page.bench.personal.library().title(role)
                && let Some(tile) = pane
                    .stage
                    .record
                    .layout
                    .workspace_mut()
                    .and_then(|f| f.workspace.tile_mut(TileId(id.0)))
            {
                tile.title = title;
            }
            pane.stage.dirty = true;
            if window {
                if pane.stage.detached.is_some() {
                    detach::floating(pane, TileId(id.0));
                } else {
                    detach::request(page, TileId(id.0));
                }
            }
        },
        Err(error) => pane.status = error,
    }
    page.shared.dirty.set(true);
}

pub(in crate::web_tree) fn cancel(page: &mut TreePage) -> bool {
    let Some(pane) = &mut page.forme else {
        return false;
    };
    let interaction = &mut pane.stage.activities;
    let active = interaction.press.take().is_some() | interaction.menu.take().is_some();
    interaction.cue = None;
    if active {
        page.shared.dirty.set(true)
    }
    active
}

fn pointer(page: &mut TreePage, role: Role, event: PointerEvent) {
    let Some(pane) = &mut page.forme else { return };
    let interaction = &mut pane.stage.activities;
    match (event.phase, event.button) {
        (PointerPhase::Down, PointerButton::Secondary) => {
            interaction.press = None;
            interaction.cue = None;
            interaction.menu = Some((role, 0));
            event.prop.prevent_default();
            event.prop.stop_propagation();
            page.shared.dirty.set(true);
        },
        (PointerPhase::Down, PointerButton::Primary) => {
            interaction.press = Some((event.pointer_id, event.local, false));
            event.capture_pointer();
        },
        (PointerPhase::Cancel, _) => {
            interaction.press = None;
            interaction.cue = None;
            page.shared.dirty.set(true);
        },
        (PointerPhase::Move | PointerPhase::Up, _) => {
            let Some((id, start, moved)) = &mut interaction.press else {
                // Escape already cancelled the captured press. Do not turn
                // its release over the source into an ordinary button click.
                if event.phase == PointerPhase::Up {
                    event.prop.prevent_default();
                }
                return;
            };
            if *id != event.pointer_id {
                return;
            }
            *moved |= (event.local.0 - start.0).hypot(event.local.1 - start.1) >= 5.;
            let drag = *moved;
            if event.phase == PointerPhase::Up {
                interaction.press = None;
            }
            if !drag {
                return;
            }
            event.prop.prevent_default();
            let hit = event.area.and_then(|area| {
                let (x, y) = area.local;
                if x < 0. || y < 0. || x >= area.size.0 || y >= area.size.1 {
                    return Some((None, DropTarget::Outside));
                }
                interaction
                    .targets
                    .borrow()
                    .iter()
                    .rev()
                    .find_map(|(rect, target)| {
                        let (left, top, w, h) = *rect;
                        (x >= left && y >= top && x < left + w && y < top + h)
                            .then(|| (Some(*rect), target.clone()))
                    })
            });
            page.shared.dirty.set(true);
            if event.phase != PointerPhase::Up {
                interaction.cue = hit.and_then(|(rect, _)| rect);
                return;
            }
            interaction.cue = None;
            let target = hit.map(|(_, target)| target);
            if let Some(target) = target {
                place(page, role, Place::Drop(target))
            }
        },
        _ => {},
    }
}

pub(super) fn source(control: Child, role: Role) -> Child {
    Box::new(
        on_key(
            on_pointer(
                el("div", control).attr("class", "activity-source"),
                move |p: &mut TreePage, e| pointer(p, role, e),
            ),
            move |p: &mut TreePage, e: cambium::KeyEvent| {
                if matches!(e.key, Key::Named(NamedKey::ContextMenu))
                    || e.mods.shift && matches!(e.key, Key::Named(NamedKey::F10))
                {
                    if let Some(pane) = &mut p.forme {
                        pane.stage.activities.menu = Some((role, 0));
                    }
                    e.prevent_default();
                    e.stop_propagation();
                    p.shared.dirty.set(true);
                }
            },
        )
        .focusable(false),
    )
}

pub(in crate::web_tree) fn menu(page: &TreePage) -> Option<Child> {
    if let Some(menu) = scope_navigation::history_menu::popup(page) { return Some(menu); }
    let interaction = &page.forme.as_ref()?.stage.activities;
    if let Some((x, y, w, h)) = interaction.cue {
        return Some(Box::new(el("div", ()).attr("class", "forme-drop-cue")
            .attr("aria-hidden", "true")
            .attr("style", format!("left:{x}px;top:{y}px;width:{w}px;height:{h}px;z-index:38;background:rgba(85,145,205,0.14);"))));
    }
    let (role, index) = interaction.menu?;
    let choices = [
        ("Open beside", Place::Beside),
        ("Open in new window", Place::Window),
    ];
    let rows = choices
        .into_iter()
        .enumerate()
        .map(|(i, (label, placement))| {
            cambium::shell_control(
                label,
                label,
                ShellControl {
                    pressed: Some(index == i),
                    ..Default::default()
                },
                move |p: &mut TreePage, _| place(p, role, placement.clone()),
            )
        })
        .collect();
    let dismiss = cambium::on_click(
        el("div", ()).attr(
            "style",
            "position:absolute;left:0;top:0;width:100%;height:100%;",
        ),
        |p: &mut TreePage, _| {
            cancel(p);
        },
    );
    Some(Box::new(
        el(
            "div",
            (
                dismiss,
                el("div", cambium::shell_popup("Place activity", rows)).attr(
                    "style",
                    "position:absolute;left:56px;top:52px;width:225px;max-width:75%;",
                ),
            ),
        )
        .attr(
            "style",
            "position:absolute;left:0;top:0;width:100%;height:100%;z-index:38;",
        ),
    ))
}

pub(in crate::web_tree) fn menu_key(page: &mut TreePage, key: &Key) -> bool {
    if scope_navigation::history_menu::key(page,key) { return true; }
    let Some(pane) = &mut page.forme else {
        return false;
    };
    let Some((role, index)) = pane.stage.activities.menu else {
        return false;
    };
    match key {
        Key::Named(NamedKey::ArrowDown | NamedKey::ArrowUp | NamedKey::Tab) => {
            pane.stage.activities.menu = Some((role, 1 - index))
        },
        Key::Named(NamedKey::Enter | NamedKey::Space) => place(
            page,
            role,
            if index == 0 {
                Place::Beside
            } else {
                Place::Window
            },
        ),
        _ => return false,
    }
    page.shared.dirty.set(true);
    true
}

pub(super) fn measure(
    ctx: &AppCtx<TreePage, Logic, Child>,
    stage: &Stage,
    root: genet_scripted_dom::NodeId,
    compact: bool,
) {
    let mut targets = stage.activities.targets.borrow_mut();
    targets.clear();
    if compact {
        return;
    }
    let handle = ctx.runner.dom();
    let dom = handle.borrow();
    for node in dom.all_with_class(root, "frisket-content") {
        let Some(tile) = cambium::content_target(&*dom, node) else {
            continue;
        };
        let Some((x, y, w, h)) = ctx.painted_rect(node) else {
            continue;
        };
        if let Some(zones) = stage.record.layout.activity_zones(tile, (x, y, w, h)) {
            targets.extend(zones);
        }
    }
    for node in dom.all_with_class(root, "frisket-tab") {
        let Some(tile) = cambium::tab_target(&*dom, node) else {
            continue;
        };
        let Some((x, y, w, h)) = ctx.painted_rect(node) else {
            continue;
        };
        if let Some((stack, index)) = stage.record.layout.tab_position(tile) {
            targets.push((
                (x, y, w * 0.5, h),
                DropTarget::Stack {
                    stack: stack.clone(),
                    index,
                },
            ));
            targets.push((
                (x + w * 0.5, y, w * 0.5, h),
                DropTarget::Stack {
                    stack,
                    index: index + 1,
                },
            ));
        }
    }
}
