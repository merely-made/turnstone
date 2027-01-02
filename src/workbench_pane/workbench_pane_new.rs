use super::*;

impl WorkbenchPane {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = WorkbenchState {
            cells: Vec::new(),
            history_page: None,
            notice: None,
            read_actions: Vec::new(),
            viewport_w: 0.0,
            viewport_h: 0.0,
        };
        let runner = WbRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            workbench_view as fn(&WorkbenchState) -> WbView,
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
            tiling: WorkbenchTiling::default(),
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

    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<WbActivate> {
        let _: Vec<()> = self.runner.dispatch_key(event);
        self.runner
            .state()
            .cells
            .iter()
            .filter(|cell| cell.strip.selected != cell.synced_active)
            .filter_map(|cell| cell.members.get(cell.strip.selected).copied())
            .map(WbActivate)
            .collect()
    }

    pub(crate) fn take_read_actions(&mut self) -> Vec<crate::action::Action> {
        let mut actions = Vec::new();
        self.runner
            .update(|state| actions = std::mem::take(&mut state.read_actions));
        actions
    }

    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }

    pub(crate) fn reveal_focus(&mut self) {
        if let Some(node) = self.runner.focus() {
            self.layout.reveal(&self.dom.borrow(), node, &mut self.scroll);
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
        let geom = app
            .workbench_for_pane(pane_id)
            .map(|workbench| workbench.to_arrangement().1)
            .unwrap_or(None);
        let scale = app.pane_layout_scale(pane_id);
        let logical = |rect: Rect| {
            Rect::new(
                rect.x / scale,
                rect.y / scale,
                rect.w / scale,
                rect.h / scale,
            )
        };
        self.tiling = crate::workbench_tiling::place_reading_workbench(
            app,
            pane_id,
            geom.as_ref(),
            Rect::new(0.0, 0.0, pane_w, pane_h),
        );
        let graph = app
            .graph_for_pane(pane_id)
            .and_then(|graph| app.graph_runtimes.canvas(graph));
        let label_of = |member: Uuid| -> String {
            graph
                .and_then(|canvas| canvas.graph().get_node_by_id(member))
                .map(|(_, n)| {
                    if n.title.trim().is_empty() {
                        n.url().to_string()
                    } else {
                        n.title.clone()
                    }
                })
                .unwrap_or_else(|| "gone".to_string())
        };
        let cells: Vec<CellView> = self
            .tiling
            .cells
            .iter()
            .map(|c| {
                let targets = c.members.iter().map(|&id| app.read_target(pane_id, id)).collect::<Vec<_>>();
                let target = targets.get(c.active).copied();
                let labels = targets
                    .iter()
                    .map(|target| {
                        app.reading_title(target.id(), label_of(app.live_document(*target)))
                    })
                    .collect();
                let shown = target
                    .filter(|t| !app.is_source(*t) || app.content.get(t.id()).is_some())
                    .map(|t| app.shown_content(t));
                let state = shown.map(|node| app.content.get(node));
                let not_shown = shown.and_then(|node| app.not_shown(node));
                let hint = match state {
                    Some(Some(NodeContent::Live)) => String::new(),
                    Some(Some(NodeContent::Requested)) => "content loading".to_string(),
                    Some(Some(NodeContent::AwaitingInput)) => "content needs input".to_string(),
                    Some(Some(NodeContent::AwaitingCustody)) => {
                        "Waiting for profile unlock".to_string()
                    },
                    Some(Some(NodeContent::AwaitingIdentity)) => {
                        "content needs a client identity".to_string()
                    },
                    Some(Some(NodeContent::AwaitingTrust)) => {
                        "content needs a certificate decision".to_string()
                    },
                    Some(Some(
                        NodeContent::Failed(_)
                        | NodeContent::Refused(_)
                        | NodeContent::Unreached(_),
                    )) => String::new(),
                    Some(Some(NodeContent::NoView)) => "no page view for this address".to_string(),
                    Some(None) => "content off — Toggle live content".to_string(),
                    None => String::new(),
                };
                CellView {
                    toolbar: logical(c.toolbar_rect()),
                    targets,
                    target,
                    find_enabled: target.is_some_and(|target| {
                        app.content.facts(app.shown_content(target))
                            .is_some_and(|facts| facts.capabilities.find_in_page.is_available())
                    }),
                    text_controls: target.is_some_and(|t| app.has_reading_controls(t)),
                    preferences: target.map(|t| app.reading.preferences(t)).unwrap_or_default(),
                    find: target.and_then(|t| app.reading.find.get(&t)).cloned().unwrap_or_default(),
                    tabs: logical(c.tab_rect()),
                    body: logical(c.body()),
                    vertical: matches!(
                        c.tab_edge,
                        crate::chrome_layout::TabEdge::Left | crate::chrome_layout::TabEdge::Right
                    ),
                    appearance_role: c.active_member().map(|node| {
                        crate::surface::appearance::workbench_appearance_role(pane_id, node)
                    }),
                    members: c.members.clone(),
                    rect: logical(c.rect),
                    labels,
                    strip: TabStrip::new(c.active).with_label("Reading documents"),
                    synced_active: c.active,
                    hint,
                    not_shown,
                }
            })
            .collect();
        let previous = self.runner.state();
        let hints_changed = previous.cells.len() != cells.len()
            || previous.cells.iter().zip(&cells).any(|(a, b)| {
                let (was, is) = ((&a.hint, &a.not_shown), (&b.hint, &b.not_shown));
                was != is || a.body.w != b.body.w || a.body.h != b.body.h
            });
        if hints_changed {
            let dom = self.dom.borrow();
            let root = self
                .mount
                .as_ref()
                .map_or_else(|| dom.document(), cambium::RetainedMount::node);
            for node in dom.all_with_class(root, "wb-body") {
                self.layout.reset_element_scroll(&dom, node);
            }
        }
        let history_page = (app.history_page.open && app.history_page_read_pane() == Some(pane_id))
            .then(|| {
                (
                    app.history_page.model.clone(),
                    app.effective_history_config(),
                    app.history_page.focused_control,
                    app.history_page.loading,
                )
            });
        self.runner.update(|state| {
            state.cells = cells;
            state.history_page = history_page;
            state.notice = app.reading.workbench_notice.clone();
            state.viewport_w = pane_w / scale;
            state.viewport_h = pane_h / scale;
        });
    }

    pub fn tiling(&self) -> &WorkbenchTiling {
        &self.tiling
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        self.layout.set_scale(scale);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            workbench_sheet(),
            w,
            h,
            &mut self.scroll,
        )
    }

    pub(crate) fn scroll_body_at(&mut self, x: f32, y: f32, dy: f32) -> bool {
        let dom = self.dom.borrow();
        let root = self
            .mount
            .as_ref()
            .map_or_else(|| dom.document(), cambium::RetainedMount::node);
        let body = dom
            .all_with_class(root, "wb-body")
            .into_iter()
            .find(|node| {
                self.layout
                    .visible_rect(&dom, *node)
                    .is_some_and(|(bx, by, bw, bh)| {
                        x >= bx && x < bx + bw && y >= by && y < by + bh
                    })
            });
        body.is_some_and(|node| self.layout.scroll_element(&dom, node, dy))
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn tab_at(&self, x: f32, y: f32, _w: u32, _h: u32) -> Option<Uuid> {
        if self.is_close_at(x, y) {
            return None;
        }
        let dom = self.dom.borrow();
        let root = self
            .mount
            .as_ref()
            .map_or_else(|| dom.document(), cambium::RetainedMount::node);
        let tabs = dom.all_with_class(root, "tab");
        for &tab in &tabs {
            if let Some((tx, ty, tw, th)) = self.layout.visible_rect(&dom, tab)
                && x >= tx
                && x < tx + tw
                && y >= ty
                && y < ty + th
            {
                let member = dom
                    .attribute(
                        tab,
                        &layout_dom_api::Namespace::from(""),
                        &layout_dom_api::LocalName::from("data-tabkey"),
                    )
                    .and_then(|key| Uuid::parse_str(key).ok())?;
                return self
                    .runner
                    .state()
                    .cells
                    .iter()
                    .any(|cell| cell.members.contains(&member))
                    .then_some(member);
            }
        }
        let within = |node| {
            self.layout
                .visible_rect(&dom, node)
                .is_some_and(|(rx, ry, rw, rh)| x >= rx && x < rx + rw && y >= ry && y < ry + rh)
        };
        if dom
            .all_with_class(root, "read-header")
            .into_iter()
            .any(within)
            && !dom
                .all_with_class(root, "shell-control")
                .into_iter()
                .any(within)
        {
            return self.tiling.cell_at(x, y)
                .filter(|cell| cell.members.len() == 1 && cell.tab_rect().w <= 0.0)
                .and_then(|cell| cell.active_member());
        }
        None
    }

    pub(crate) fn is_close_at(&self, x: f32, y: f32) -> bool {
        let dom = self.dom.borrow();
        let root = self
            .mount
            .as_ref()
            .map_or_else(|| dom.document(), cambium::RetainedMount::node);
        ["tab-close", "read-header-trailing"]
            .into_iter()
            .any(|class| {
                dom.all_with_class(root, class).into_iter().any(|node| {
                    self.layout
                        .visible_rect(&dom, node)
                        .is_some_and(|(cx, cy, cw, ch)| {
                            x >= cx && x < cx + cw && y >= cy && y < cy + ch
                        })
                })
            })
    }

    pub(crate) fn selector_point(
        &self,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        if !selector.matches_surface("workbench") {
            return Ok(None);
        }
        let dom = self.dom.borrow();
        if !self.layout.has_current_snapshot(&dom) {
            return Err("retained Workbench snapshot is unavailable or stale");
        }
        let root = self
            .mount
            .as_ref()
            .map_or_else(|| dom.document(), cambium::RetainedMount::node);
        let tabs = dom.all_with_class(root, "tab");
        let mut point = None;
        for node in self.layout.matching_nodes(&dom, selector) {
            let Some((x, y, width, height)) = self.layout.visible_rect(&dom, node) else {
                continue;
            };
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            if point.is_some() {
                return Err("multiple visible Workbench tabs match");
            }
            point = Some((
                x + width / 2.0,
                y + if tabs.contains(&node) {
                    height / 8.0
                } else {
                    height / 2.0
                },
            ));
        }
        Ok(point)
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<WbActivate> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            workbench_sheet(),
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        if let Some(node) = hit {
            let _: Vec<()> = self.runner.dispatch_click(node, PointerClick::at((x, y)));
        }
        self.runner
            .state()
            .cells
            .iter()
            .filter(|c| c.strip.selected != c.synced_active)
            .filter_map(|c| c.members.get(c.strip.selected).copied())
            .map(WbActivate)
            .collect()
    }

    pub(crate) fn drag_handle(&self, title: &str, rect: [f32; 4]) -> Option<(f32, f32)> {
        if let Some(point) = self.resolve(&taproot::Selector::class("tab-main").containing(title), rect) {
            return Some(point);
        }
        let mut handles = self.runner.state().cells.iter().zip(&self.tiling.cells).filter_map(|(cell, placement)| {
            if cell.members.len() != 1 || cell.tabs.w > 0.0 || !cell.labels.first()?.contains(title) {
                return None;
            }
            let bar = placement.toolbar_rect();
            let x = bar.x + bar.w * 0.5;
            let y = bar.y + bar.h * 0.5;
            (self.tab_at(x, y, 0, 0)? == cell.members[0]).then_some((rect[0] + x, rect[1] + y))
        });
        let handle = handles.next()?;
        handles.next().is_none().then_some(handle)
    }

    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("workbench") {
            return None;
        }
        let dom = self.dom.borrow();
        self.layout
            .first_selector_point(&dom, sel)
            .map(|(x, y)| (rect[0] + x, rect[1] + y))
    }
}
