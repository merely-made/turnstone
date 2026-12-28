use std::cell::RefCell;
use std::rc::Rc;

use crate::app::App;
use crate::panes::roster::{self, ROSTER_TABS};
use crate::roster_view::with_roster_input;
use cambium::{AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, PointerClick};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

type RosterState = roster::RosterState<crate::pane_binding::BindingViewState>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RosterAction {
    Binding(crate::pane_binding::BindingIntent),
    Navigate(String),
    Part(uuid::Uuid),
}

impl cambium::Action for RosterAction {}

type RosterView = Box<dyn AnyView<RosterState, RosterAction, GenetCtx, GenetElement>>;
type RosterRunner =
    GenetAppRunner<RosterState, fn(&RosterState) -> RosterView, RosterView, RosterAction>;

fn roster_pane(state: &RosterState) -> RosterView {
    let binding = crate::pane_binding::binding_view(
        &state.binding,
        |s: &mut RosterState| &mut s.binding,
        RosterAction::Binding,
    );
    roster::view(state, binding, |target| {
        if target.is_part {
            RosterAction::Part(target.member)
        } else {
            RosterAction::Navigate(target.url)
        }
    })
}

#[cfg(test)]
pub fn grid_row_center_y(idx: usize) -> f32 {
    let spec = roster::roster_spec(0.0);
    crate::ui::TABLIST_HEIGHT
        + spec.header_height
        + idx as f32 * spec.row_height
        + spec.row_height / 2.0
}

pub fn tab_label(idx: usize) -> &'static str {
    ROSTER_TABS[idx.min(ROSTER_TABS.len() - 1)]
}

pub struct RosterGrid {
    dom: DomHandle,
    runner: RosterRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl RosterGrid {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = RosterState::new(Default::default());
        let runner = RosterRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            roster_pane as fn(&RosterState) -> RosterView,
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

    pub(crate) fn show_focus(&mut self, active: bool) {
        let focused = if active { self.runner.focus() } else { None };
        self.layout.set_focus_highlight(focused);
    }

    pub(crate) fn focus_highlight(&self) -> Option<genet_scripted_dom::NodeId> {
        self.layout.focus_highlight()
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
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<RosterAction> {
        if matches!(event.key, cambium::Key::Named(cambium::NamedKey::Escape))
            && self.runner.state().binding.expanded
        {
            self.runner.update(|state| state.binding.expanded = false);
            return Vec::new();
        }
        self.runner.dispatch_key(event)
    }
    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }
    pub(crate) fn reveal_focus(&mut self) {
        if let Some(node) = self.runner.focus() {
            self.layout
                .reveal(&self.dom.borrow(), node, &mut self.scroll);
        }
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

    pub fn sync(&mut self, app: &App, pane_id: crate::panes::PaneId, pane_w: f32, pane_h: f32) {
        let content_height = self.content_height();
        self.runner.update(|state| {
            state.binding.sync(app, pane_id);
            if let Some(height) = content_height {
                state.fit(height);
            }
            with_roster_input(app, pane_id, |input, parts| {
                state.rows.set_parts(parts);
                state.sync(input, pane_w, pane_h)
            });
        });
        self.scroll.follow_rows(self.runner.state().overflow());
    }

    fn content_height(&self) -> Option<f32> {
        let dom = self.dom.borrow();
        if !self.layout.has_current_snapshot(&dom) {
            return None;
        }
        let body = dom.dom_children(self.runner.root()).last()?;
        let (_, y, _, height) = self.layout.painted_rect(&dom, body)?;
        Some((y + height) / self.layout.scale())
    }

    pub fn selected_tab(&self) -> (usize, &'static str) {
        let i = self.runner.state().tabs.selected;
        (i, ROSTER_TABS[i.min(ROSTER_TABS.len() - 1)])
    }

    #[cfg(test)]
    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("roster") {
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

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        self.layout.set_scale(scale);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::cambium_shell_sheet(),
            w,
            h,
            &mut self.scroll,
        )
    }

    #[cfg(test)]
    pub(crate) fn defer_layout_check(&mut self) {
        assert!(self.mount.is_none(), "measure a standalone Roster");
        self.layout.defer_roster_check();
    }

    #[cfg(test)]
    pub(crate) fn verify_frame(&mut self) -> cambium_rootstock::LayoutUpdate {
        self.layout.verify_roster_frame(&self.dom.borrow())
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        if self.runner.state().overflow().is_some() {
            let dy = dy / self.layout.scale();
            self.runner.update(|state| state.scroll_by(dy));
            self.scroll.follow_rows(self.runner.state().overflow());
            self.scroll.nudge(dx, 0.0);
        } else {
            self.scroll.nudge(dx, dy);
        }
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
            || self
                .content_height()
                .is_some_and(|height| !self.runner.state().fits(height))
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<RosterAction> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::cambium_shell_sheet(),
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        let actions = match hit {
            Some(node) => self.runner.dispatch_click(node, PointerClick::at((x, y))),
            None => Vec::new(),
        };
        tracing::debug!(
            x,
            y,
            w,
            h,
            hit = ?hit.map(|n| n.raw()),
            rows = self.runner.state().row_count(),
            viewport_h = self.runner.state().viewport_h,
            actions = actions.len(),
            "roster grid click"
        );
        actions
    }
}

#[cfg(test)]
#[path = "cambium_pane/tests.rs"]
mod tests;
