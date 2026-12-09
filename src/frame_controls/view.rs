// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(super) fn view(s: &State) -> View {
    let mounts = s.mounts.clone();
    let model = WorkspaceModel {
        workspace: &s.workspace,
        current: s.current,
        float_layer_visible: true,
    };
    let fill = move |tile: &workbench::Tile| match mounts.get(&tile.id) {
        Some(mount) => Slot::View(Box::new(
            cambium::component(
                mount.clone(),
                |_| (),
                |_, _, _| {},
                |mount, _| Box::new(mount.view::<(), ()>()),
                |_: &mut State, _: ()| {},
            )
            .probe_id(format!("pane:{}", tile.id.0)),
        )),
        None => Slot::Surface,
    };
    let on_event = |s: &mut State, event| s.events.push(event);
    // The frame's own markup is untouched until the drawer is an overlay.
    if s.presentation.stacks.is_empty() {
        Box::new(cambium::workspace_view(&model, on_event, fill))
    } else {
        Box::new(cambium::workspace_view_presented_with_marks(
            &model,
            &|_| None,
            &s.presentation,
            on_event,
            |s: &mut State, event| s.presented.push(event),
            fill,
        ))
    }
}