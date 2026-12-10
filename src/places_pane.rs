// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The Places pane: the place's status rows as a Utility Drawer tab (D45,
//! D48, D49).
//!
//! It holds what the retired `PlaceStatus` Omnibar mode showed: the lines
//! `PlaceState::status_lines` words, read from app truth each frame, so a
//! place that changes under the pane is redrawn rather than refreshed by
//! hand. A founder also sees one row per other member with a `Revoke`
//! button; the button runs the same [`Action::RevokePlaceMember`] the palette's
//! "Revoke place member ..." row runs. Founding and joining stay the Place Ask.
//!
//! The markup is Cambium's sectioned-list vocabulary (`list`,
//! `list-section-title`, `list-row`), assembled here because
//! `cambium::sectioned_list` rows are text-only: they carry neither
//! `role=status` nor a button.

mod rows;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, PointerClick, button, el,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::action::Action;
use crate::app::App;
pub(crate) use rows::places_row_texts;
use rows::{EMPTY, PlacesRow, places_rows};

/// What a press in the pane asks the shell to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacesIntent {
    /// Revoke this member of the open place.
    Revoke { member: [u8; 32] },
}

impl PlacesIntent {
    pub fn into_action(self) -> Action {
        match self {
            Self::Revoke { member } => Action::RevokePlaceMember { member },
        }
    }
}

impl cambium::Action for PlacesIntent {}

struct PlacesState {
    rows: Vec<PlacesRow>,
    viewport_w: f32,
    viewport_h: f32,
}

type PlacesView = Box<dyn AnyView<PlacesState, PlacesIntent, GenetCtx, GenetElement>>;
type PlacesRunner =
    GenetAppRunner<PlacesState, fn(&PlacesState) -> PlacesView, PlacesView, PlacesIntent>;

fn title(text: &str) -> PlacesView {
    Box::new(
        el::<_, PlacesState, PlacesIntent>("div", text.to_string())
            .attr("class", "list-section-title")
            .attr("role", "heading"),
    )
}

fn status_row(text: &str) -> PlacesView {
    Box::new(
        el::<_, PlacesState, PlacesIntent>("div", text.to_string())
            .attr("class", "list-row")
            .attr("role", "status"),
    )
}

fn revoke_row(member: [u8; 32], who: &str, name: &str) -> PlacesView {
    Box::new(
        el::<_, PlacesState, PlacesIntent>(
            "div",
            (
                el::<_, PlacesState, PlacesIntent>("span", who.to_string()),
                button("Revoke", move |_: &mut PlacesState, _: PointerClick| {
                    Some(PlacesIntent::Revoke { member })
                })
                .attr("class", "setting-apply")
                .attr("aria-label", name.to_string()),
            ),
        )
        .attr("class", "list-row"),
    )
}

fn places_view(state: &PlacesState) -> PlacesView {
    let mut children: Vec<PlacesView> = Vec::new();
    let statuses: Vec<&str> = state
        .rows
        .iter()
        .filter_map(|row| match row {
            PlacesRow::Status(text) => Some(text.as_str()),
            PlacesRow::Revoke { .. } => None,
        })
        .collect();
    children.push(title("Place status"));
    if statuses.is_empty() {
        children.push(Box::new(
            el::<_, PlacesState, PlacesIntent>("div", EMPTY.to_string())
                .attr("class", "list-row muted"),
        ));
    }
    children.extend(statuses.into_iter().map(status_row));
    let revokes: Vec<PlacesView> = state
        .rows
        .iter()
        .filter_map(|row| match row {
            PlacesRow::Revoke { member, who, name } => Some(revoke_row(*member, who, name)),
            PlacesRow::Status(_) => None,
        })
        .collect();
    if !revokes.is_empty() {
        children.push(title("Members"));
        children.extend(revokes);
    }
    Box::new(
        el::<_, PlacesState, PlacesIntent>(
            "div",
            el::<_, PlacesState, PlacesIntent>("div", children).attr("class", "list"),
        )
        .attr("class", "pane")
        .attr(
            "style",
            format!(
                "width: {}px; height: {}px;",
                state.viewport_w, state.viewport_h
            ),
        ),
    )
}

/// The Places pane: a retained cambium runner over the place state.
pub struct PlacesPane {
    dom: DomHandle,
    runner: PlacesRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    // Drop the runner and its widget resources before final mount custody.
    mount: Option<cambium::RetainedMount>,
}

impl Default for PlacesPane {
    fn default() -> Self {
        Self::new()
    }
}

impl PlacesPane {
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = PlacesState {
            rows: Vec::new(),
            viewport_w: 0.0,
            viewport_h: 0.0,
        };
        let runner = PlacesRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            places_view as fn(&PlacesState) -> PlacesView,
            state,
        );
        Self {
            mount: mount.clone(),
            dom,
            runner,
            scroll: crate::ui::PaneScroll::new(),
            layout: crate::ui::RetainedLayout::new_at(
                mount.as_ref().map(cambium::RetainedMount::node),
            ),
        }
    }

    pub(crate) fn inline_focus(&self) -> Option<genet_scripted_dom::NodeId> {
        self.runner.focus()
    }
    pub(crate) fn focus_inline(&mut self, node: genet_scripted_dom::NodeId) -> bool {
        let Some(mount) = &self.mount else {
            return false;
        };
        if !cambium_rootstock::WindowDom::new(&self.dom.borrow(), mount.node()).contains(node) {
            return false;
        }
        self.runner.set_focus(Some(node));
        true
    }
    pub(crate) fn inline_selector(
        &self,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        self.layout.selector_point(&self.dom.borrow(), selector)
    }
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<PlacesIntent> {
        self.runner.dispatch_key(event)
    }
    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }
    pub(crate) fn inline_accepts_text(&self) -> bool {
        self.layout
            .editable_focus(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_cursor_area(&self) -> Option<(f32, f32, f32, f32)> {
        self.layout
            .cursor_area(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_mount(&self) -> Option<cambium::RetainedMount> {
        self.mount.clone()
    }
    pub(crate) fn unbind_inline(&mut self) {
        self.layout.unbind_inline();
    }
    pub(crate) fn bind_inline(&mut self, layout: &crate::ui::InlineLayoutHandle) {
        if let Some(mount) = &self.mount {
            self.layout.bind_inline(layout, mount);
        }
    }

    /// Refresh from the place state at the pane's size.
    pub fn sync(&mut self, app: &App, pane_w: f32, pane_h: f32) {
        let rows = places_rows(app);
        self.runner.update(|state| {
            state.rows = rows;
            state.viewport_w = pane_w;
            state.viewport_h = pane_h;
        });
    }

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        self.layout.set_scale(scale);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            &mut self.scroll,
        )
    }

    /// Wheel delta from the shell.
    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    /// Whether the overlay bars still need repainting as they fade.
    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    /// Route a click at pane-local `(x, y)`.
    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<PlacesIntent> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        match hit {
            Some(node) => self.runner.dispatch_click(node, PointerClick::at((x, y))),
            None => Vec::new(),
        }
    }

    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("places") {
            return None;
        }
        let dom = self.dom.borrow();
        self.layout
            .first_selector_point(&dom, sel)
            .map(|(x, y)| (rect[0] + x, rect[1] + y))
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }
}
