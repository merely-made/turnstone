use std::cell::RefCell;
use std::rc::Rc;

use cambium::projection_table::{ProjectionTable, projection_table};
use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, GridColumn, GridSpec, PointerClick,
    TabStrip, data_grid_with, el, lens, on_click, tab_strip,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::app::App;
use crate::roster_view::{
    RosterFieldGridRow, RosterGraphSource, RosterGridRow, RosterLinkGridRow, roster_data_for_pane,
};

#[path = "cambium_pane/projection.rs"]
mod projection;
#[path = "cambium_pane/sort.rs"]
mod sort;
#[path = "cambium_pane/tabs.rs"]
mod tabs;

const TABLE_TAB: usize = 4;
const ROSTER_TABS: [&str; 5] = ["Nodes", "Links", "Subgraphs", "Fields", "Table"];

struct RosterState {
    binding: crate::pane_binding::BindingViewState,
    tabs: TabStrip,
    rows: Vec<RosterGridRow>,
    links: Vec<RosterLinkGridRow>,
    fields: Vec<RosterFieldGridRow>,
    subgraphs: Vec<crate::roster_view::SubgraphRow>,
    source: Option<RosterGraphSource>,
    projection: projection::RosterProjection,
    sorts: [sort::TabSort; 4],
    viewport_w: f32,
    viewport_h: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RosterAction {
    Binding(crate::pane_binding::BindingIntent),
    Navigate(String),
}

impl cambium::Action for RosterAction {}

type RosterView = Box<dyn AnyView<RosterState, RosterAction, GenetCtx, GenetElement>>;
type RosterRunner =
    GenetAppRunner<RosterState, fn(&RosterState) -> RosterView, RosterView, RosterAction>;

fn roster_spec(viewport_w: f32) -> GridSpec {
    let (node_w, address_w) = if viewport_w.is_finite() && viewport_w > 160.0 {
        let node_w = (viewport_w * 0.40).floor().max(88.0);
        let address_w = (viewport_w - node_w).max(72.0);
        (node_w, address_w)
    } else {
        (240.0, 360.0)
    };
    GridSpec {
        columns: vec![
            GridColumn::new("Node", node_w),
            GridColumn::new("Address", address_w),
        ],
        row_height: 26.0,
        header_height: 28.0,
        overscan: 4,
    }
}

fn roster_pane(state: &RosterState) -> RosterView {
    let strip = lens(
        |tabs: &mut TabStrip| tab_strip::<RosterAction>(tabs, &ROSTER_TABS),
        |state: &mut RosterState| &mut state.tabs,
    );
    let body: RosterView = match state.tabs.selected {
        0 => roster_grid(state),
        1 => tabs::links_tab(state),
        2 => tabs::subgraphs_tab(state),
        3 => tabs::fields_tab(state),
        TABLE_TAB => match state.projection.table.as_ref() {
            Some(_) => Box::new(lens(
                |table: &mut ProjectionTable| projection_table::<RosterAction>(table),
                |state: &mut RosterState| state.projection.table.as_mut().unwrap(),
            )),
            None => Box::new(
                el::<_, RosterState, RosterAction>(
                    "div",
                    if state.source.is_some() {
                        "Could not open the graph table."
                    } else {
                        "No graph is bound to this Roster."
                    },
                )
                .attr("class", "pane-empty"),
            ),
        },
        _ => roster_grid(state),
    };
    Box::new(
        el::<_, RosterState, RosterAction>(
            "div",
            (
                crate::pane_binding::binding_view(
                    &state.binding,
                    |s: &mut RosterState| &mut s.binding,
                    RosterAction::Binding,
                ),
                strip,
                body,
            ),
        )
        .attr("class", "pane roster-pane")
        .attr(
            "style",
            format!(
                "width: {}px; height: {}px;",
                state.viewport_w, state.viewport_h
            ),
        ),
    )
}

fn roster_grid(state: &RosterState) -> RosterView {
    let keys = &state.sorts[0];
    let order = sort::order(keys, &sort::NODE_FIELDS, state.rows.len(), |row, col| {
        let r = &state.rows[row];
        if col == 0 { r.title.clone() } else { r.url.clone() }
    });
    let cell_rows: Vec<RosterGridRow> = order.iter().map(|&i| state.rows[i].clone()).collect();
    let class_rows = cell_rows.clone();
    data_grid_with(
        &roster_spec(state.viewport_w),
        cell_rows.len(),
        (state.viewport_h - crate::ui::TABLIST_HEIGHT).max(0.0),
        0.0,
        move |row, col| {
            let (text, url) = match cell_rows.get(row) {
                Some(r) if col == 0 => (r.title.clone(), r.url.clone()),
                Some(r) => (r.url.clone(), r.url.clone()),
                None => (String::new(), String::new()),
            };
            Box::new(on_click(
                el::<_, RosterState, RosterAction>("div", text).attr("class", "roster-cell"),
                move |_state: &mut RosterState, _click: PointerClick| {
                    RosterAction::Navigate(url.clone())
                },
            )) as RosterView
        },
        |state: &mut RosterState, col: usize| sort::press(&mut state.sorts[0], &sort::NODE_FIELDS, col),
        move |row| {
            class_rows
                .get(row)
                .filter(|r| r.selected)
                .map(|_| "grid-row-selected".to_string())
        },
        &sort::options(keys, &sort::NODE_FIELDS),
        |_: &mut RosterState, _: cambium::KeyEvent| {},
    )
}

pub fn grid_row_center_y(idx: usize) -> f32 {
    let spec = roster_spec(0.0);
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
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = RosterState {
            binding: Default::default(),
            tabs: TabStrip::new(0).with_label("Roster"),
            rows: Vec::new(),
            links: Vec::new(),
            fields: Vec::new(),
            subgraphs: Vec::new(),
            source: None,
            projection: Default::default(),
            sorts: Default::default(),
            viewport_w: 0.0,
            viewport_h: 0.0,
        };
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
        let data = roster_data_for_pane(app, pane_id);
        self.runner.update(|state| {
            state.binding.sync(app, pane_id);
            state.source = data.source;
            state.rows = data.rows;
            state.links = data.links;
            state.fields = data.fields;
            state.subgraphs = data.subgraphs;
            state.viewport_w = pane_w;
            state.viewport_h = pane_h;
            state.sync_projection();
        });
    }

    pub fn selected_tab(&self) -> (usize, &'static str) {
        let i = self.runner.state().tabs.selected;
        (i, ROSTER_TABS[i.min(ROSTER_TABS.len() - 1)])
    }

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

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        let state = self.runner.state();
        if state.tabs.selected == TABLE_TAB && state.projection.table.is_some() {
            self.runner.update(|state| {
                if let Some(table) = &mut state.projection.table {
                    table.scroll_by(dy);
                }
            });
        } else {
            self.scroll.nudge(dx, dy);
        }
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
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
            rows = self.runner.state().rows.len(),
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
