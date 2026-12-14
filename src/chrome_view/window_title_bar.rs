// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(super) const CAPTION_BUTTON_WIDTH: f32 = 36.0;

pub(super) fn caption_width(zoom: f32) -> f32 {
    if cfg!(target_os = "macos") {
        0.0
    } else {
        3.0 * CAPTION_BUTTON_WIDTH * zoom
    }
}

// The mark and the overlaid compass must agree on whether they share the
// leading edge, including when native caption insets force the tiny layout.
pub(super) fn merged_navigation_width(win: &WindowChrome, zoom: f32) -> f32 {
    win.w - win.titlebar_insets.left - win.titlebar_insets.right
        - caption_width(zoom) - 64.0 * zoom - 12.0
}

pub(super) fn window_title_bar(state: &ChromeState, win: &WindowChrome, slot: usize) -> ChromeView {
    let height = navigation_height(state.zoom).max(win.titlebar_insets.height);
    let merged = win.primary && state.shellbar_visible && !state.layout.toolbar_bottom;
    let title: cambium::TitleBarSlot<ChromeState> = Box::new(
        el(
            "div",
            (
                el("span", if merged { "" } else { "Turnstone" })
                    .attr("class", "turnstone-title-name"),
                el(
                    "span",
                    if merged {
                        String::new()
                    } else {
                        win.context.clone()
                    },
                )
                .attr("class", "turnstone-title-context"),
            ),
        )
        .attr("class", "turnstone-title-identity"),
    );
    let ornament: cambium::TitleBarSlot<ChromeState> = Box::new(
        el("span", el("span", ()).attr("class", "turnstone-stone-vein"))
            .attr(
                "class",
                if merged && cambium::ShellDensity::for_width(
                    merged_navigation_width(win, state.zoom), state.zoom,
                ) == cambium::ShellDensity::Tiny {
                    "turnstone-stone turnstone-stone-hidden"
                } else {
                    "turnstone-stone"
                },
            )
            .attr("aria-hidden", "true"),
    );
    let commands = cambium_rootstock::WindowCommands::new();
    let open = std::rc::Rc::new(std::cell::Cell::new(false));
    let clicked = open.clone();
    let bar = cambium::title_bar(
        ornament,
        title,
        cambium_genet_winit_host::mere_button_action(move |_| clicked.set(true)),
        cambium_genet_winit_host::platform_caption_controls(&commands, &Default::default()),
    );
    let bar = cambium::map_message_result(bar, move |_: &mut ChromeState, result| {
        if open.replace(false) {
            return cambium::MessageResult::Action(ChromeIntent::OpenMere(slot));
        }
        if let Some(command) = commands.drain().into_iter().next() {
            return cambium::MessageResult::Action(ChromeIntent::WindowCaption(command));
        }
        match result {
            cambium::MessageResult::RequestRebuild => cambium::MessageResult::RequestRebuild,
            cambium::MessageResult::Stale => cambium::MessageResult::Stale,
            _ => cambium::MessageResult::Nop,
        }
    });
    Box::new(el::<_, ChromeState, ChromeIntent>("div", bar)
        .attr("class", "turnstone-title-frame")
        .attr("style", format!(
            "position:absolute; transform:translate(0px, 0px); width:{}px; height:{height}px; --titlebar-min-height:{height}px; --titlebar-gap:{}px; --turnstone-caption-width:{}px; {}",
            win.w, 10.0 * state.zoom, CAPTION_BUTTON_WIDTH * state.zoom, win.titlebar_insets.declarations(win.w),
        )))
}
