use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, PointerClick, TabBar, TabItem,
    TabStrip, arrangement, button, el, placed_with, tab_bar_view,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;
use sprigging::Placement;
use uuid::Uuid;

use crate::app::App;
use crate::content::{NodeContent, Refusal};
use crate::surface::Rect;
use crate::workbench_tiling::WorkbenchTiling;

struct CellView {
    tabs: Rect,
    body: Rect,
    vertical: bool,
    appearance_role: Option<u64>,
    members: Vec<Uuid>,
    targets: Vec<crate::reading_view::ReadTarget>,
    rect: Rect,
    labels: Vec<String>,
    strip: TabStrip,
    synced_active: usize,
    hint: String,
    refused: Option<Refused>,
    toolbar: Rect,
    target: Option<crate::reading_view::ReadTarget>,
    preferences: tabard::ReadingPreferences,
    text_controls: bool,
    find_enabled: bool,
    find: cambium::ReadFind,
}

#[derive(Clone, PartialEq)]
struct Refused {
    node: Uuid,
    refusal: Refusal,
    back: bool,
}

struct WorkbenchState {
    cells: Vec<CellView>,
    notice: Option<String>,
    read_actions: Vec<crate::action::Action>,
    viewport_w: f32,
    viewport_h: f32,
}

type WbView = Box<dyn AnyView<WorkbenchState, (), GenetCtx, GenetElement>>;
type WbRunner = GenetAppRunner<WorkbenchState, fn(&WorkbenchState) -> WbView, WbView, ()>;

pub struct WbActivate(pub Uuid);

pub struct WorkbenchPane {
    dom: DomHandle,
    runner: WbRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    tiling: WorkbenchTiling,
    mount: Option<cambium::RetainedMount>,
}

#[cfg(test)]
#[path = "workbench_pane/tests.rs"]
mod tests;

#[path = "workbench_pane/workbench_sheet.rs"]
mod workbench_sheet;
use workbench_sheet::workbench_sheet;
#[path = "workbench_pane/workbench_view.rs"]
mod workbench_view;
use workbench_view::workbench_view;
#[path = "workbench_pane/reading_toolbar.rs"]
mod reading_toolbar;
#[path = "workbench_pane/refused_page.rs"]
mod refused_page;
use reading_toolbar::reading_toolbar;
#[path = "workbench_pane/workbench_pane_new.rs"]
mod workbench_pane_new;
