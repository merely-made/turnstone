// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use cambium::catalogue::ids;

/// A projection of a command in the current context. Neither the translated
/// label nor the current page target determines toolbar identity or ordering.
pub(super) struct Item {
    id: &'static str,
    icon: &'static str,
    pub name: &'static str,
    pub intent: Option<ChromeIntent>,
    menu: Option<ChromeMenu>,
    pressed: Option<bool>,
    in_panes: bool,
    pub hint: String,
}

impl Item {
    fn new(
        id: &'static str,
        icon: &'static str,
        name: &'static str,
        intent: Option<ChromeIntent>,
    ) -> Self {
        Self {
            id,
            icon,
            name,
            intent,
            menu: None,
            pressed: None,
            in_panes: false,
            hint: name.into(),
        }
    }

    fn popup(id: &'static str, icon: &'static str, name: &'static str, menu: ChromeMenu) -> Self {
        Self {
            menu: Some(menu),
            in_panes: true,
            ..Self::new(id, icon, name, None)
        }
    }

    pub fn button(self, state: &ChromeState) -> ChromeView {
        let parts = (0..5)
            .map(|i| {
                el::<_, ChromeState, ChromeIntent>("span", ())
                    .attr("class", format!("shell-icon-part shell-icon-part-{i}"))
            })
            .collect::<Vec<_>>();
        let face = el("span", parts)
            .attr(
                "class",
                format!("shell-activity-mark shell-mark-{}", self.icon),
            )
            .attr("aria-hidden", "true");
        let disabled = self.intent.is_none() && self.menu.is_none();
        let mut button = el(
            "button",
            (
                face,
                el("span", self.hint.clone())
                    .attr("class", "action-hint")
                    .attr("aria-hidden", "true"),
            ),
        )
        .attr("class", "shell-control toolbar-command")
        .attr("data-command", self.id)
        .attr("aria-label", self.name)
        .attr("title", self.hint)
        .attr("aria-disabled", disabled.to_string());
        if let Some(pressed) = self.pressed {
            button = button.attr("aria-pressed", pressed.to_string());
        }
        if let Some(menu) = self.menu {
            button = button.attr("aria-expanded", (state.menu == Some(menu)).to_string());
        }
        if disabled {
            return Box::new(button.attr("disabled", ""));
        }
        Box::new(cambium::clickable(
            button,
            move |state: &mut ChromeState, _: PointerClick| {
                if let Some(menu) = self.menu {
                    Some(super::menu_button::toggle_menu(state, menu))
                } else {
                    self.intent.clone()
                }
            },
        ))
    }
}

fn items(state: &ChromeState, density: cambium::ShellDensity) -> Vec<Item> {
    let wide = density == cambium::ShellDensity::Wide;
    let tiny = density == cambium::ShellDensity::Tiny;
    let (id, icon, name, intent) = if state.fetching {
        (ids::NAV_STOP, "stop", "Stop", ChromeIntent::Stop)
    } else {
        (ids::NAV_RELOAD, "reload", "Reload", ChromeIntent::Reload)
    };
    let mut items = vec![Item::new(
        id,
        icon,
        name,
        state.focused_node.map(|_| intent),
    )];
    if let (Some(member), Some(command)) = (state.focused_node, state.page_media_action) {
        use crate::action::PageMediaCommand::*;
        let (id, icon, name) = match command {
            MarkIn => ("media.mark-in", "mark-in", "Mark in on playing media"),
            MarkOut => ("media.mark-out", "mark-out", "Mark out on playing media"),
            Send => ("media.send", "send", "Send marked audio to Woodshed"),
            Cancel => ("media.discard", "discard", "Discard page audio marks"),
        };
        items.push(Item::new(
            id,
            icon,
            name,
            Some(ChromeIntent::PageMedia(member, command)),
        ));
    }
    items.push(Item {
        pressed: Some(state.focused_kept),
        hint: if state.focused_kept {
            "Kept"
        } else {
            "Keep page"
        }
        .into(),
        ..Item::new(
            "page.keep",
            "keep",
            "Keep page",
            state
                .focused_node
                .filter(|_| !state.focused_kept)
                .map(ChromeIntent::KeepNode),
        )
    });
    if state.downloading > 0 {
        items.push(Item {
            hint: format!("Downloads in progress: {}", state.downloading),
            ..Item::new(
                "page.downloads",
                "downloads",
                "Downloads in progress",
                Some(ChromeIntent::Downloads),
            )
        });
    }
    // The overlay drawer hides until summoned, and a compact or regular bar
    // has no Inspect or History button to summon it, so both keep this one
    // (D54, D62). It reopens the drawer at its last tab, closes it while it
    // shows, and opens Inspect when no drawer tool is open. A tiny bar leaves
    // the drawer to the palette and chords, a wide bar has those buttons, and
    // a docked drawer gives the button nothing to do.
    if (density.is_compact() && !tiny) || (!wide && !tiny && !state.drawer_docked) {
        let (name, intent) = if state.drawer_shown {
            ("Close Drawer", ChromeIntent::DrawerOverlay(false))
        } else if state.drawer_tabs {
            ("Open Drawer", ChromeIntent::DrawerOverlay(true))
        } else {
            (
                "Open Drawer",
                ChromeIntent::Tool(crate::panes::kind::INSPECTOR.into()),
            )
        };
        items.push(Item {
            pressed: Some(state.drawer_shown),
            ..Item::new("window.drawer", "inspect", name, Some(intent))
        });
    }
    items.push(Item {
        hint: format!("Pages in this map: {}", state.documents.len()),
        ..Item::popup(
            "map.pages",
            "tabs",
            "Pages in this map",
            ChromeMenu::Documents,
        )
    });
    items.push(Item {
        hint: format!("Page connections: {}", state.connections.len()),
        ..Item::popup(
            "page.connections",
            "map",
            "Page connections",
            ChromeMenu::Connections,
        )
    });
    for (id, icon, name, target) in [
        ("scope.peek", "peek", "Peek below", &state.peek_below),
        (
            "page.layout",
            "read",
            "Preview reading layout",
            &state.peek_forme,
        ),
    ] {
        items.push(Item {
            in_panes: true,
            ..Item::new(
                id,
                icon,
                name,
                target
                    .clone()
                    .map(|t| ChromeIntent::FocusCard(crate::focus_card::Command::Peek(t))),
            )
        });
    }
    // Trail is retired (D47). Below a wide bar the Drawer button stands in
    // for Inspect.
    if wide && !state.layout.activity_rail {
        let kind = crate::panes::kind::INSPECTOR;
        items.push(Item {
            in_panes: true,
            pressed: Some(
                state
                    .tools
                    .iter()
                    .any(|(k, _, visible)| k == kind && *visible),
            ),
            ..Item::new(
                "pane.inspect",
                "inspect",
                "Inspect",
                Some(ChromeIntent::Tool(kind.into())),
            )
        });
    }
    // History is Overview at Recent (D47), so it is a command, not a tool the
    // Rail carries: a wide bar offers it with the Rail on or off.
    if wide {
        items.push(Item::new(
            "browser.history",
            "trail",
            "Show history",
            Some(ChromeIntent::History),
        ));
    }
    items
}

/// Budget along the owning row, after platform reservations. Geometry is
/// shared by the frame, navigation, popup and editor; never store overflow.
pub(super) struct Row {
    pub left: f32,
    pub width: f32,
    pub mark: bool,
    pub mere: bool,
    pub collapsed: bool,
    pub short_trust: bool,
    /// The bar's density tier at this width, which decides the Drawer and
    /// History buttons and the address zone's strips.
    pub density: cambium::ShellDensity,
    /// Every command has its own button: nothing was displaced into Panes.
    pub fits: bool,
    pub commands: Vec<Item>,
    pub overflow: Vec<Item>,
}

impl Row {
    pub fn new(state: &ChromeState, win: &WindowChrome) -> Self {
        let merged = !state.layout.toolbar_bottom;
        let (start, end) = if merged {
            (
                win.titlebar_insets.left,
                win.w
                    - win.titlebar_insets.right
                    - super::window_title_bar::caption_width(state.zoom),
            )
        } else {
            (0.0, win.w)
        };
        let density = cambium::ShellDensity::for_width(end - start, state.zoom);
        let mut commands = items(state, density);
        // 90 compass, two 4px gaps, 30 overflow. Give the address a real
        // editing width, even with the short trust badge. Icons are 30 + 2.
        let minimum = 90.0 + 8.0 + 30.0 + (144.0 * state.zoom).max(132.0);
        // At 320px with a 156px native left inset only 164px remain.
        // Give the warning and magnifier their 32px before outside gutters.
        let gutter = ((end - start - 160.0) * 0.5).clamp(0.0, 6.0);
        let room = end - start - 2.0 * gutter;
        let full = minimum + 32.0 * commands.len() as f32;
        let mark = merged && room >= full + 38.0 + 32.0;
        let mere = !merged || room >= full + 38.0;
        let left = start + if mark { 38.0 } else { gutter };
        let width = (end - left - gutter - if merged && mere { 38.0 } else { 0.0 }).max(0.0);
        let count = ((width - minimum) / 32.0).floor() as usize;
        let fits = count >= commands.len();
        let mut overflow = commands.split_off(count.min(commands.len()));
        overflow.retain(|item| !item.in_panes);
        if !mere {
            overflow.push(Item::new(
                "mere.open",
                "mere",
                "Mere",
                Some(ChromeIntent::OpenMere(0)),
            ));
        }
        let field_width = width - 128.0 - 32.0 * commands.len() as f32;
        let short_trust = field_width < 240.0 * state.zoom;
        commands.push(Item::popup(
            "window.panes",
            "more",
            "Panes",
            ChromeMenu::Panes,
        ));
        Self {
            left,
            width,
            mark,
            mere,
            short_trust,
            density,
            fits,
            collapsed: width < minimum,
            commands,
            overflow,
        }
    }
}
