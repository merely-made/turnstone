// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The caption buttons keep the toolbar commands' 30px box and 2px gap.
const CAPTION_BUTTON_WIDTH: f32 = 30.0;
const CAPTION_GAP: f32 = 2.0;

pub(super) fn caption_width() -> f32 {
    if cfg!(target_os = "macos") {
        0.0
    } else {
        3.0 * CAPTION_BUTTON_WIDTH + 2.0 * CAPTION_GAP
    }
}

pub(super) fn window_title_bar(state: &ChromeState, win: &WindowChrome, slot: usize) -> ChromeView {
    let height = navigation_height(state.zoom).max(win.titlebar_insets.height);
    let merged = win.primary && state.shellbar_visible && !state.layout.toolbar_bottom;
    let row = merged.then(|| toolbar::Row::new(state, win));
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
                if row.as_ref().is_some_and(|r| !r.mark) {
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
        if row.as_ref().is_none_or(|r| r.mere) {
            cambium_genet_winit_host::mere_button_action(move |_| clicked.set(true))
        } else {
            Box::new(el("span", ()))
        },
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
            "position:absolute; transform:translate(0px, 0px); width:{}px; height:{height}px; --titlebar-min-height:{height}px; --titlebar-padding:6px; --titlebar-gap:6px; --turnstone-caption-width:{CAPTION_BUTTON_WIDTH}px; --cambium-title-bar-caption-gap:{CAPTION_GAP}px; --cambium-title-bar-caption-mark-size:{}px; {}",
            win.w, state.layout.window_button_icons.px(), win.titlebar_insets.declarations(win.w),
        )))
}
