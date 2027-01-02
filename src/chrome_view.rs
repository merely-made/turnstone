use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetCtx, GenetElement, GenetMultiRunner, PointerClick, ProjectionId,
    TextInput, caret_field_children, el, on_click, status_note,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::{LayoutDom, LayoutDomMut};

use crate::app::App;
use crate::panes::named::history::menu::Direction as HistoryDirection;
use crate::panes::{ChromeEdge, ChromePlacement};
use crate::ui::{CARD_TOP, CARD_W, OmnibarState, Suggestion};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapDetail {
    pane: crate::panes::PaneId,
    graph: crate::panes::GraphId,
    choice: Option<bool>,
    default: bool,
}

impl crate::app::App {
    pub(crate) fn map_detail_control(&self) -> Option<MapDetail> {
        let pane = self.graph_command_pane()?;
        Some(MapDetail {
            pane,
            graph: self.graph_for_pane(pane)?,
            choice: self.graph_views.detail(pane),
            default: self.shell_chrome_config().appearance.adaptive_map_detail,
        })
    }

    pub(crate) fn change_map_detail(&mut self, target: MapDetail, choice: Option<bool>) {
        // A stale chrome click cannot change a replacement pane or graph.
        if self.map_detail_control() == Some(target) {
            self.graph_views.set_detail(target.pane, choice);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChromeIntent {
    Named(String),
    Customize(String),
    WindowCaption(cambium_rootstock::WindowCommand),
    OpenMere(usize),
    CommitRow(usize),
    ToggleKeep(usize),
    Scope(crate::scope_navigation::ScopeCommand),
    TabHistory(bool),
    HistoryTo(crate::panes::named::history::menu::Stop),
    FocusCard(crate::focus_card::Command),
    Connection(crate::connection_answer::Command),
    Reload,
    Stop,
    KeepNode(uuid::Uuid),
    PageMedia(uuid::Uuid, crate::action::PageMediaCommand),
    Address,
    Activity(
        crate::controls::places::Role,
        crate::panes::ActivityPlacement,
    ),
    WorkspaceMap(bool),
    Tool(String),
    ResourceNeighborhood,
    Downloads,
    ReadMember(uuid::Uuid),
    ActivateView(uuid::Uuid),
    EditRelationship(crate::relationship_navigation::RelationshipEdit),
    RevealMember(uuid::Uuid),
    Site(crate::app::sites::Command),
    Layout(crate::chrome_layout::ChromeLayout),
    AllPanes,
    Territory,
    FitGraph,
    MapDetail(MapDetail, Option<bool>),
    MenuChanged,
    Find(cambium::ReadEvent),
    Permission {
        request: crate::user_agent_decision::UserAgentRequestKey,
        choice: crate::user_agent_decision::PermissionChoice,
    },
    FocusAuthentication(crate::user_agent_decision::AuthenticationField),
    ToggleAuthenticationMemory,
    SubmitAuthentication(crate::user_agent_decision::UserAgentRequestKey),
    CancelAuthentication(crate::user_agent_decision::UserAgentRequestKey),
    HistoryPage(crate::history_page::HistoryPageAction),
}

#[derive(Clone, Debug, PartialEq)]
struct RowView {
    text: String,
    class: &'static str,
    commit: Option<usize>,
    keep: Option<bool>,
}

#[derive(Clone, PartialEq)]
enum DecisionCard {
    Permission {
        request: crate::user_agent_decision::UserAgentRequestKey,
        prompt: String,
        queued: usize,
        submitting: bool,
        error: Option<String>,
    },
    Authentication {
        request: crate::user_agent_decision::UserAgentRequestKey,
        prompt: String,
        queued: usize,
        username: TextInput,
        password: TextInput,
        field: crate::user_agent_decision::AuthenticationField,
        remember_for_process: Option<bool>,
        submitting: bool,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
struct WindowChrome {
    context: String,
    w: f32,
    h: f32,
    caption: Option<String>,
    primary: bool,
    titlebar_insets: cambium_rootstock::TitlebarInsets,
    scale: f32,
}

struct ChromeState {
    project: crate::application::Application,
    forme_fields: std::collections::BTreeMap<usize, Vec<FormeFieldControl>>,
    focus_cards: Vec<crate::focus_card::CardView>,
    connection: connection_card::Shown,
    peek_selected: Option<crate::focus_card::Target>,
    peek_below: Option<crate::focus_card::Target>,
    map_detail: Option<MapDetail>,
    peek_forme: Option<crate::focus_card::Target>,
    relation_targets: Vec<(
        crate::relationship_navigation::RelationshipTarget,
        crate::focus_card::Target,
    )>,
    menu: Option<ChromeMenu>,
    menu_selected: usize,
    personal:std::sync::Arc<crate::controls::Library>,
    available:std::collections::BTreeSet<String>,
    hot_member:Option<(String,usize)>,
    history_rows: Vec<crate::panes::named::history::menu::Stop>,
    documents_start: usize,
    relationships_start: usize,
    relationship_source: Option<crate::relationship_navigation::RelationshipSource>,
    relationship_editor: navigation_menu::RelationshipEditor,
    editable_assertions: Vec<crate::relationship_navigation::EditableAssertion>,
    layout: crate::chrome_layout::ChromeLayout,
    base_activity: Option<crate::panes::PaneKindId>,
    activity_cue: Option<crate::surface::Rect>,
    territory: bool,
    tools: Vec<(String, String, bool)>,
    connections: Vec<crate::relationship_navigation::RelationshipRow>,
    documents: Rc<Vec<page_list::PageEntry>>,
    page_count: usize,
    reading_stacks: Vec<Vec<(uuid::Uuid, String, bool)>>,
    windows: Vec<WindowChrome>,
    open: bool,
    inline_address: bool,
    inline_anchor: Option<(f32, f32, f32)>,
    omnibar_input: TextInput,
    omnibar_selection: Vec<cambium::StyleRange>,
    rows: Vec<RowView>,
    omnibar_placement: ChromePlacement,
    pointer_card: Option<PointerCard>,
    shellbar_placement: ChromePlacement,
    shellbar_visible: bool,
    zoom: f32,
    scope_controls: cambium::scope_navigation::ScopeControls<cambium::scope_navigation::HistoryTarget>,
    scope_crumbs: Vec<crate::scope_navigation::ScopeCrumb>,
    tab_history: [bool; 2],
    focused_node: Option<uuid::Uuid>,
    focused_kept: bool,
    page_media_action: Option<(uuid::Uuid, crate::action::PageMediaCommand)>,
    fetching: bool,
    fetch_status: Option<String>,
    address: Option<String>,
    trust: Option<crate::browse::TrustMark>,
    connection_report: Vec<(String, String)>,
    site_filtering: Option<bool>,
    page_note: Option<String>,
    downloading: usize,
    link_preview: Option<String>,
    find: cambium::ReadFind,
    decision: Option<DecisionCard>,
    history_overlay: Option<HistoryOverlay>,
}

#[derive(Clone, Debug, PartialEq)]
struct FormeFieldControl {
    pane: crate::panes::PaneId,
    field: cambium::ScopeField,
    target: crate::focus_card::Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChromeMenu {
    History(HistoryDirection),
    Activity(crate::controls::places::Role, u32),
    Panes,
    Connections,
    ConnectionReport,
    Documents,
}

type ChromeView = Box<dyn AnyView<ChromeState, ChromeIntent, GenetCtx, GenetElement>>;

type ChromeLogic = Box<dyn FnMut(&ChromeState) -> ChromeView>;

pub struct ChromeSurfaces {
    dom: DomHandle,
    runner: GenetMultiRunner<ChromeState, ChromeLogic, ChromeView, ChromeIntent>,
    projections: Vec<ProjectionId>,
    layouts: Vec<crate::ui::RetainedSubtreeLayout>,
    appearance: crate::shell_services::AppearanceConfig,
    card_leaves: sprigging::LeafRegistry<u64>,
    card_paint: sprigging::RenderedLeaves,
    held_command:Option<String>,
    menu_origin:Option<crate::controls::personal::Origin>,
    history_press: Option<history_button::Press>,
    menu_opener: Option<genet_scripted_dom::NodeId>,
    page_list: page_list::PageList,
    /// The open connection answer takes the keys until a press lands elsewhere.
    connection_keys: bool,
    /// Shown from the first key, or when the card takes the focus by itself.
    connection_ring: bool,
    area: Option<ChromeArea>,
    area_at: usize,
    focus_shown: bool,
    downloading: crate::sections::PageRead<usize>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Pointed {
    pub(crate) covers: bool,
    pub(crate) changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResearchWheel {
    Outside,
    Consumed,
    Advance(i32),
}

#[cfg(test)]
#[path = "chrome_view/tests.rs"]
pub(crate) mod tests;

#[path = "chrome_view/impl_cambium_action_for_chrome_intent.rs"]
mod impl_cambium_action_for_chrome_intent;
#[path = "chrome_view/impl_std_fmt_debug_for_decision.rs"]
mod impl_std_fmt_debug_for_decision;
#[path = "chrome_view/scope_chrome_intent.rs"]
mod scope_chrome_intent;
use scope_chrome_intent::scope_chrome_intent;
#[path = "chrome_view/connection_card.rs"]
mod connection_card;
#[path = "chrome_view/context_cards_visible.rs"]
mod context_cards_visible;
use context_cards_visible::context_cards_visible;
#[path = "chrome_view/field_controls_visible.rs"]
mod field_controls_visible;
use field_controls_visible::field_controls_visible;
#[path = "chrome_view/window_chrome_view.rs"]
mod window_chrome_view;
use window_chrome_view::window_chrome_view;
#[path = "chrome_view/window_title_bar.rs"]
mod window_title_bar;
mod page_list;
mod toolbar;
use window_title_bar::window_title_bar;
#[cfg(test)]
#[path = "chrome_view/titlebar_height.rs"]
mod titlebar_height;
#[cfg(test)]
pub(crate) use titlebar_height::titlebar_height;
#[path = "chrome_view/browser_button.rs"]
mod browser_button;
use browser_button::browser_button;
#[path = "chrome_view/browser_control.rs"]
mod browser_control;
use browser_control::browser_control;
#[path = "chrome_view/address_pill.rs"]
mod address_pill;
use address_pill::address_pill;
#[path = "chrome_view/selected_button.rs"]
mod selected_button;
use selected_button::selected_button;
#[path = "chrome_view/menu_button.rs"]
mod menu_button;
use menu_button::menu_button;
#[path = "chrome_view/activity_button.rs"]
mod activity_button;
mod history_button;
mod history_overlay;
use history_overlay::{HistoryOverlay, history_overlay};
mod personal;
#[cfg(test)]
mod personal_tests;
use activity_button::activity_button;
#[path = "chrome_view/navigation_height.rs"]
mod navigation_height;
pub(crate) use navigation_height::navigation_height;
#[path = "chrome_view/status_height.rs"]
mod status_height;
use status_height::status_height;
#[path = "chrome_view/workspace_area.rs"]
mod workspace_area;
pub(crate) use workspace_area::workspace_area;
#[path = "chrome_view/workspace_area_for_window.rs"]
mod workspace_area_for_window;
pub(crate) use workspace_area_for_window::workspace_area_for_window;
#[path = "chrome_view/chrome_position.rs"]
mod chrome_position;
pub(crate) use chrome_position::{
    INLINE_ADDRESS_ATTR, PointerCard, chrome_position, omnibar_card_frame,
};
#[path = "chrome_view/chrome_logic.rs"]
mod chrome_logic;
use chrome_logic::chrome_logic;
#[path = "chrome_view/row_text.rs"]
mod row_text;
pub(crate) use row_text::row_text;
#[path = "chrome_view/is_install_review.rs"]
mod is_install_review;
pub(crate) use is_install_review::is_install_review;
#[path = "chrome_view/append_window_navigation.rs"]
mod append_window_navigation;
#[path = "chrome_view/chrome_surfaces_click.rs"]
mod chrome_surfaces_click;
#[path = "chrome_view/menu_focus.rs"]
mod menu_focus;
use menu_focus::closes_navigation_menu;
#[path = "chrome_view/chrome_surfaces_selector_point.rs"]
mod chrome_surfaces_selector_point;
#[path = "chrome_view/chrome_surfaces_sync.rs"]
mod chrome_surfaces_sync;
#[path = "chrome_view/omnibar_caret_rect.rs"]
mod omnibar_caret_rect;
use append_window_navigation::append_window_navigation;

struct NavigationGeometry {
    zoom: f32,
    title_height: f32,
    navigation_height: f32,
    navigation_top: f32,
    height: f32,
}
#[path = "chrome_view/connection_report.rs"]
mod connection_report;
#[path = "chrome_view/navigation_menu.rs"]
mod navigation_menu;
use navigation_menu::append_navigation_menu;
#[path = "chrome_view/areas.rs"]
mod areas;
#[path = "chrome_view/pointed.rs"]
mod pointed;
pub(crate) use areas::{AreaKey, ChromeArea};

#[path = "chrome_view/retained_accessibility.rs"]
mod retained_accessibility;

#[cfg(test)]
#[path = "chrome_view/retained_accessibility_tests.rs"]
mod retained_accessibility_tests;

fn tab_history_rows(state: &ChromeState) -> impl Iterator<Item = ChromeView> + '_ {
    ["Previous page in this tab", "Next page in this tab"]
        .into_iter()
        .enumerate()
        .filter(|(index, _)| state.tab_history[*index])
        .map(|(index, label)| browser_button(label, Some(ChromeIntent::TabHistory(index == 1))))
}
