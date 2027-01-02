use super::*;

impl Shell {
    pub(super) fn note_miss(&mut self, what: &'static str, target: &str, missed: &str) {
        let swallowed = self.app.omnibar.open;
        self.app.note(crate::observe::AppEvent::InteractionMissed {
            what,
            target: target.to_string(),
        });
        if swallowed {
            tracing::warn!(%target, "{what}: the open omnibar swallowed the press");
        } else {
            tracing::warn!(%target, "{what}: {missed}");
        }
    }

    pub(in super::super) fn click_pane_row(&mut self, substr: &str) {
        let hit = self.click(&taproot::Selector::class("radio")
            .with_attr("data-engine-id", substr)
            .on_surface("inspector"))
            || self.click(&taproot::Selector::class("roster-cell").containing(substr))
            || self.click(&taproot::Selector::class("list-row").containing(substr))
            || self.click(&taproot::Selector::class("radio").containing(substr))
            || self.click(&taproot::Selector::class("setting-apply").containing(substr))
            || self.click(&taproot::Selector::class("section-row").containing(substr));
        if !hit {
            self.note_miss("click-row", substr, "no list-pane row matched");
        }
    }

    pub(in super::super) fn click_pane_tab(&mut self, label: &str) {
        if !self.click(&taproot::Selector::class("tab").containing(label)) {
            self.note_miss("click-tab", label, "no Roster tab matched");
        }
    }

    pub(in super::super) fn click_pane_node(&mut self, substr: &str) {
        let sel =
            taproot::Selector::class("graph-canvas-swatch-node").with_attr("data-key", substr);
        if !self.click(&sel) {
            self.note_miss("click-node", substr, "no pane node matched");
        }
    }

    pub(in super::super) fn deliver_wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        if self.app.user_agent_decision.is_open() {
            return;
        }
        if dy!=0. && let Some(id)=self.chrome.wheel_command(x,y,dy>0.) {
            self.invoke_named(id);return;
        }
        match self.chrome.route_research_wheel(
            &self.app,
            0,
            x,
            y,
            dy,
            self.width.max(1),
            self.height.max(1),
        ) {
            crate::chrome_view::ResearchWheel::Outside => {},
            crate::chrome_view::ResearchWheel::Consumed => {
                self.request_redraw();
                return;
            },
            crate::chrome_view::ResearchWheel::Advance(delta) => {
                self.act(Action::OmnibarMove(delta));
                return;
            },
        }
        if crate::history_page::input::covers(&self.app, (self.width, self.height), (x, y)) {
            return;
        }
        let plan = self.surface_plan();
        if let Some(hit) = crate::surface::hit_test(&plan, self.app.focus, x, y)
            && let crate::surface::SurfaceKind::Content(node) = hit.kind
        {
            self.reset_surface_cursor();
            self.content_wheel(0, hit.id, node, hit.local, (dx, dy));
            return;
        }
        if let Some(crate::surface::HitResult {
            kind: crate::surface::SurfaceKind::Graph(pane),
            ..
        }) = crate::surface::hit_test(&plan, self.app.focus, x, y)
            && self.app.graph_pane_wheel(pane, dx, dy)
        {
            self.request_redraw();
            return;
        }
        if let Some(crate::surface::HitResult {
            kind: crate::surface::SurfaceKind::Pane(pane),
            local,
            ..
        }) = crate::surface::hit_test(&plan, self.app.focus, x, y)
        {
            if dy != 0.
                && let Some(cmd) = self
                    .renderers
                    .settings
                    .get(&pane)
                    .and_then(|p| p.member_action(local, Some(dy > 0.)))
            {
                self.invoke_named(cmd);
            } else if let Some(surface) = self.renderers.contributed.get_mut(pane) {
                if surface.wheel(dx, dy, local.0, local.1)
                    == crate::contributed_surface::SurfaceRequest::Redraw
                {
                    self.request_redraw();
                }
            } else if self
                .renderers
                .workbench
                .get_mut(&pane)
                .is_some_and(|view| view.scroll_body_at(local.0, local.1, dy))
            {
                self.request_redraw();
            } else if self.renderers.scroll_pane(pane, local, dx, dy) {
                self.request_redraw();
            }
        }
    }
}
