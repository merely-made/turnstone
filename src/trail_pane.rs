use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, ListRow, ListSection, PointerClick,
    el, sectioned_list,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::app::App;
use crate::trail_view::{RowAction, TrailRow, trail_rows};

pub enum TrailPaneAction {
    Navigate(String),
    Recover(String),
    RecoverSession(String),
}

impl cambium::Action for TrailPaneAction {}

struct TrailState {
    sections: Vec<(String, Vec<TrailRow>)>,
    viewport_w: f32,
    viewport_h: f32,
}

type TrailView = Box<dyn AnyView<TrailState, TrailPaneAction, GenetCtx, GenetElement>>;
type TrailRunner =
    GenetAppRunner<TrailState, fn(&TrailState) -> TrailView, TrailView, TrailPaneAction>;

fn sectioned(rows: Vec<TrailRow>) -> Vec<(String, Vec<TrailRow>)> {
    let mut out: Vec<(String, Vec<TrailRow>)> = Vec::new();
    for row in rows {
        match row.action {
            RowAction::Title => out.push((row.text, Vec::new())),
            _ => match out.last_mut() {
                Some((_, rows)) => rows.push(row),
                None => out.push((String::new(), vec![row])),
            },
        }
    }
    out
}

fn trail_pane_view(state: &TrailState) -> TrailView {
    let sections: Vec<ListSection> = state
        .sections
        .iter()
        .map(|(title, rows)| {
            ListSection::new(
                title.clone(),
                rows.iter()
                    .map(|r| match r.action {
                        RowAction::Muted | RowAction::Title => ListRow::muted(r.text.clone()),
                        RowAction::Navigate(_) => ListRow::plain(r.text.clone()),
                        RowAction::Recover(_) | RowAction::RecoverSession(_) => {
                            ListRow::action(r.text.clone())
                        },
                    })
                    .collect(),
            )
        })
        .collect();
    let list = sectioned_list(
        &sections,
        |state: &mut TrailState, si: usize, ri: usize| -> Option<TrailPaneAction> {
            let row = state.sections.get(si)?.1.get(ri)?;
            match &row.action {
                RowAction::Navigate(url) => Some(TrailPaneAction::Navigate(url.clone())),
                RowAction::Recover(id) => Some(TrailPaneAction::Recover(id.clone())),
                RowAction::RecoverSession(id) => Some(TrailPaneAction::RecoverSession(id.clone())),
                _ => None,
            }
        },
    );
    Box::new(
        el::<_, TrailState, TrailPaneAction>("div", list)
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

pub struct TrailPane {
    dom: DomHandle,
    runner: TrailRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl TrailPane {
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = TrailState {
            sections: Vec::new(),
            viewport_w: 0.0,
            viewport_h: 0.0,
        };
        let runner = TrailRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            trail_pane_view as fn(&TrailState) -> TrailView,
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
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<TrailPaneAction> {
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

    pub fn sync(&mut self, app: &App, pane_w: f32, pane_h: f32) {
        let sections = sectioned(trail_rows(app));
        self.runner.update(|state| {
            state.sections = sections;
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

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<TrailPaneAction> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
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
            hit = ?hit.map(|n| n.raw()),
            actions = actions.len(),
            "trail pane click"
        );
        actions
    }

    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("trail") {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pane_with_rows() -> TrailPane {
        let mut pane = TrailPane::new();
        pane.runner.update(|state| {
            state.sections = vec![
                (
                    "Recent".to_string(),
                    vec![
                        TrailRow {
                            text: "example.com/".into(),
                            action: RowAction::Navigate("https://example.com/".into()),
                        },
                        TrailRow {
                            text: "no more".into(),
                            action: RowAction::Muted,
                        },
                    ],
                ),
                (
                    "Removed".to_string(),
                    vec![TrailRow {
                        text: "Recover beta".into(),
                        action: RowAction::Recover("beta-id".into()),
                    }],
                ),
            ];
            state.viewport_w = 400.0;
            state.viewport_h = 600.0;
        });
        let _ = pane.scene(400, 600, 1.0);
        pane
    }

    #[test]
    fn clicking_a_row_bubbles_its_affordance() {
        let mut pane = pane_with_rows();
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("example.com"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the Recent row must be drawn");
        let actions = pane.click(x, y, 400, 600);
        assert!(
            matches!(&actions[..], [TrailPaneAction::Navigate(url)] if url == "https://example.com/"),
            "the Recent row must bubble its url"
        );
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("Recover beta"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the Recover row must be drawn");
        let actions = pane.click(x, y, 400, 600);
        assert!(
            matches!(&actions[..], [TrailPaneAction::Recover(id)] if id == "beta-id"),
            "the Recover row must bubble its node id"
        );
    }

    #[test]
    fn a_muted_row_is_inert() {
        let mut pane = pane_with_rows();
        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("no more"),
                [0.0, 0.0, 400.0, 600.0],
            )
            .expect("the muted row is drawn");
        assert!(
            pane.click(x, y, 400, 600).is_empty(),
            "a muted row click must bubble nothing"
        );
    }
}
