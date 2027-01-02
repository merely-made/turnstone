use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use cambium::preferences::{AppPreferences, Preferences};
use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, Keyed, LifecycleEventSink, button,
    el, status_note,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;
use surface_api::settings::{SettingSpec, SettingValue, SettingsProjection};
use pandect::{ApplicationSettings, ShellbarEdge};
use workbench::SettingsRef;

use crate::settings_provider::SettingsBinding;
use crate::settings_provider::{
    APPLICATION_REFERENCE, ApplicationSettingsProvider, SharedApplicationSettingsOwner,
};
use crate::shell_services::{ShellChromeConfig, ThemeMode};

#[derive(Clone, Debug, PartialEq)]
pub struct ChromeSettings {
    theme_id: Option<String>,
    theme_mode: Option<String>,
    page_colors: bool,
    reader_colors: pandect::ReaderColors,
    gpu_map: bool,
    adaptive_map_detail: bool,
    document_palettes: std::sync::Arc<crate::shell_services::DocumentPalettes>,
    /// What was chosen, resolved for the preferences below.
    theme: Option<std::sync::Arc<tabard::ResolvedThemeChoice>>,
    preferences: AppPreferences,
    interface_font_properties: String,
    ui_zoom: f32,
    shellbar_edge: ShellbarEdge,
    shellbar_hidden: bool,
    cascade_budget: u32,
    pub(crate) engine_enablement: crate::engine_enablement::EngineEnableSet,
    omnibar_enter_page: Option<pandect::OmnibarEnter>,
    omnibar_enter_map: Option<pandect::OmnibarEnter>,
    omnibar_search: Option<String>,
    omnibar_search_template: Option<String>,
    history_page: pandect::HistoryPageSettings,
    browser_chords: crate::shell_services::BrowserChords,
    page_cache_mb: u32,
    filter_lists: std::sync::Arc<crate::filter_lists::Choices>,
    network: std::sync::Arc<pandect::NetworkSettings>,
}

impl From<&ApplicationSettings> for ChromeSettings {
    fn from(settings: &ApplicationSettings) -> Self {
        let catalog = crate::appearance::ThemeCatalog {
            path: PathBuf::new(),
            registry: Default::default(),
            error: None,
        };
        Self::from_catalog(settings, &catalog, Preferences::default())
    }
}

fn document_palettes(
    theme: Option<&tabard::ResolvedThemeChoice>,
    look: tabard::SystemLook,
) -> std::sync::Arc<crate::shell_services::DocumentPalettes> {
    use crate::shell_services::DocumentPalettes;
    match theme {
        None if !look.high_contrast => DocumentPalettes::built_in(),
        theme => DocumentPalettes::resolve(theme, look.high_contrast).into(),
    }
}

impl ChromeSettings {
    fn from_catalog(
        settings: &ApplicationSettings,
        catalog: &crate::appearance::ThemeCatalog,
        system: Preferences,
    ) -> Self {
        let theme = settings.theme.as_ref().map(crate::appearance::choice_of);
        let preferences = AppPreferences {
            system,
            choices: crate::settings_provider::preferences::choices(settings),
        };
        let look = crate::appearance::look(preferences);
        let resolved = theme
            .as_ref()
            .and_then(|choice| catalog.resolve_in(choice, look).ok());
        Self {
            theme_id: theme
                .as_ref()
                .map(|theme| theme.theme_id.clone())
                .filter(|id| !id.is_empty()),
            theme_mode: theme
                .as_ref()
                .and_then(|theme| theme.theme_mode.as_ref())
                .map(|mode| mode.as_key()),
            interface_font_properties: theme
                .as_ref()
                .map(|choice| catalog.interface_font_properties(&choice.fonts))
                .unwrap_or_default(),
            page_colors: settings.page_colors,
            reader_colors: settings.reader_colors,
            gpu_map: settings.gpu_map,
            adaptive_map_detail: settings.adaptive_map_detail,
            document_palettes: document_palettes(resolved.as_ref(), look),
            theme: resolved.map(Into::into),
            preferences,
            ui_zoom: settings.ui_zoom,
            shellbar_edge: settings.shellbar_edge,
            shellbar_hidden: settings.shellbar_hidden,
            cascade_budget: settings.cascade_budget,
            engine_enablement: crate::engine_enablement::EngineEnableSet::from_disabled(
                &settings.disabled_engines,
            ),
            omnibar_enter_page: settings.omnibar_enter_page,
            omnibar_enter_map: settings.omnibar_enter_map,
            omnibar_search: settings.omnibar_search.clone(),
            omnibar_search_template: settings.omnibar_search_template.clone(),
            history_page: settings.history_page.clone(),
            browser_chords: crate::shell_services::BrowserChords::with_stored(&settings.key_chords),
            page_cache_mb: settings
                .page_cache_mb
                .unwrap_or(crate::site_data::DEFAULT_MB),
            filter_lists: crate::filter_lists::Choices::of(settings).into(),
            network: settings.network.clone().into(),
        }
    }

    pub(crate) fn from_provider(
        provider: &ApplicationSettingsProvider,
        system: Preferences,
    ) -> Self {
        Self::from_catalog(provider.settings(), provider.catalog(), system)
    }

    /// The same settings where the system says this.
    pub(crate) fn in_system(mut self, system: Preferences) -> Self {
        self.preferences.system = system;
        let look = crate::appearance::look(self.preferences);
        if let Some(theme) = &self.theme {
            match crate::appearance::resolve_again(theme, look) {
                Ok(theme) => self.theme = Some(theme.into()),
                Err(error) => tracing::warn!(%error, "the theme stays as it was"),
            }
        }
        self.document_palettes = document_palettes(self.theme.as_deref(), look);
        self
    }

    pub fn cascade_budget(&self) -> u32 {
        self.cascade_budget
    }

    pub fn page_cache_mb(&self) -> u32 {
        self.page_cache_mb
    }

    pub fn filter_lists(&self) -> &std::sync::Arc<crate::filter_lists::Choices> {
        &self.filter_lists
    }

    pub fn network(&self) -> &pandect::NetworkSettings {
        &self.network
    }

    pub fn theme_id(&self) -> Option<&str> {
        self.theme_id.as_deref()
    }

    pub fn theme_mode(&self) -> Option<&str> {
        self.theme_mode.as_deref()
    }

    pub fn ui_zoom(&self) -> f32 {
        self.ui_zoom
    }

    #[cfg(test)]
    pub fn shellbar_edge(&self) -> ShellbarEdge {
        self.shellbar_edge
    }

    pub fn shellbar_visible(&self) -> bool {
        !self.shellbar_hidden
    }

    pub(crate) fn apply_to(&self, chrome: &mut ShellChromeConfig) {
        chrome.shellbar.placement =
            crate::panes::ChromePlacement::Docked(match self.shellbar_edge {
                ShellbarEdge::Left => crate::panes::ChromeEdge::Left,
                ShellbarEdge::Right => crate::panes::ChromeEdge::Right,
                ShellbarEdge::Top => crate::panes::ChromeEdge::Top,
                ShellbarEdge::Bottom => crate::panes::ChromeEdge::Bottom,
            });
        chrome.shellbar.visible = self.shellbar_visible();
        chrome.appearance.theme_id = self.theme_id.clone();
        chrome.appearance.theme_mode = ThemeMode::from_setting(self.theme_mode());
        chrome.appearance.ui_zoom = self.ui_zoom();
        chrome.appearance.page_colors = self.page_colors;
        chrome.appearance.reader_colors = self.reader_colors;
        chrome.appearance.gpu_map = self.gpu_map;
        chrome.appearance.adaptive_map_detail = self.adaptive_map_detail;
        chrome.appearance.document_palettes = self.document_palettes.clone();
        chrome.appearance.preferences = self.preferences;
        let theme = self.theme.as_deref();
        chrome.appearance.theme_presentation = theme.map(|theme| theme.presentation.clone());
        chrome.appearance.theme_typography = theme
            .map(|theme| theme.theme.typography.clone())
            .unwrap_or_default();
        chrome.appearance.interface_font_properties = self.interface_font_properties.clone();
        use crate::ui::web_search::{ENTER_FROM_MAP, ENTER_FROM_PAGE};
        chrome.omnibar.enter_page = self.omnibar_enter_page.unwrap_or(ENTER_FROM_PAGE);
        chrome.omnibar.enter_map = self.omnibar_enter_map.unwrap_or(ENTER_FROM_MAP);
        chrome.omnibar.search = self.omnibar_search.clone();
        chrome.omnibar.search_template = self.omnibar_search_template.clone();
        chrome.history_page = self.history_page.clone();
        chrome.browser_chords = self.browser_chords.clone();
    }
}

mod live_settings;
pub use live_settings::LiveSettingsHandle;
mod commands;
#[cfg(test)]
use commands::apply_value;

mod network_form;
mod state;
use state::{RowState, SettingsState};

type SettingsView = Box<dyn AnyView<SettingsState, (), GenetCtx, GenetElement>>;
type SettingsRunner =
    GenetAppRunner<SettingsState, fn(&SettingsState) -> SettingsView, SettingsView, ()>;

mod composition;

mod blocks;
mod prose;
mod members;
mod result_drag;
#[cfg(test)]
mod block_tests;
mod workflow_ui;
mod buttons;
mod controls_ui;
mod view;
use view::settings_view;
mod arrangement;
mod editor;
mod editor_host;
mod record_host;
mod row_commands;
#[cfg(test)]
mod section_bench;
mod source_sync;

pub(crate) fn validate_record(
    config: &crate::panes::PaneConfig,
    view: &crate::panes::PaneViewState,
) -> Result<(), String> {
    arrangement::validate_record(config, view)
}

pub struct SettingsPane {
    member: Option<members::Press>,
    result_drag: Option<result_drag::Drag>,
    dom: DomHandle,
    runner: SettingsRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl SettingsPane {
    #[cfg(test)]
    pub fn new(data_root: PathBuf) -> Self {
        Self::with_live_settings(data_root, None)
    }

    #[cfg(test)]
    pub fn with_live_settings(
        data_root: PathBuf,
        live_settings: Option<LiveSettingsHandle>,
    ) -> Self {
        Self::new_in(None, data_root, live_settings)
    }
    pub(crate) fn new_in(
        mount: Option<cambium::RetainedMount>,
        data_root: PathBuf,
        live_settings: Option<LiveSettingsHandle>,
    ) -> Self {
        let (provider, status) = match ApplicationSettingsProvider::load(&data_root) {
            Ok(provider) => (provider, String::new()),
            Err(error) => (
                ApplicationSettingsProvider::from_failed_load(data_root, error.to_string()),
                format!("Could not load application settings: {error}"),
            ),
        };
        let live_settings =
            live_settings.unwrap_or_else(|| LiveSettingsHandle::new(provider.settings()));
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = SettingsState::new(provider, live_settings, status);
        let runner = SettingsRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            settings_view as fn(&SettingsState) -> SettingsView,
            state,
        );
        Self {
            member: None,
            result_drag: None,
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
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) {
        let _: Vec<()> = self.runner.dispatch_key(event);
        self.flush_editor_commands();
    }
    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }
    pub(crate) fn reveal_focus(&mut self) {
        if let Some(node) = self.runner.focus() {
            self.layout.reveal(&self.dom.borrow(), node, &mut self.scroll);
        }
    }
    pub(crate) fn reveal_section(&mut self, section: &str) -> Option<bool> {
        let dom = self.dom.borrow();
        let mount = self.mount.as_ref().map(cambium::RetainedMount::node);
        let from = mount.unwrap_or_else(|| dom.document());
        let node = crate::ui::section_in(&dom, from, section)?;
        Some(self.layout.bring_to_top(&dom, node, &mut self.scroll))
    }

    pub(crate) fn reveal_control(&mut self, selector: &taproot::Selector) -> bool {
        let dom = self.dom.borrow();
        let mut nodes = self.layout.matching_nodes(&dom, selector).into_iter()
            .filter(|&node| self.layout.painted_rect(&dom, node).is_some());
        let Some(node) = nodes.next() else { return false };
        nodes.next().is_none() && self.layout.bring_to_top(&dom, node, &mut self.scroll)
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
    pub fn sync(&mut self) {
        self.flush_editor_commands();
        let focused=self.result_focus();
        self.runner.update(|state| {
            state.bench.focused = focused;
            if state.bench.role.is_none()
                && let Some(id) = state.bench.personal.take_edit()
            {
                buttons::start(state, &id);
            }
            commands::refresh_settings(state);
        });
        self.include_reactive_mutations();
    }

    pub(crate) fn include_reactive_mutations(&self) {
        let state = self.runner.state();
        if state.input_queue_error.borrow().is_some() {
            crate::reactive_render::mark_input_gap();
        }
        if let Some(queue) = &state.input_queue {
            if queue.has_gap() {
                crate::reactive_render::mark_input_gap();
            }
            crate::reactive_render::include_mutations(&queue.latest_mutations());
        } else {
            crate::reactive_render::mark_input_gap();
        }
    }

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        let records = self
            .runner
            .state()
            .input_queue
            .as_ref()
            .map(|queue| queue.latest_mutations())
            .unwrap_or_default();
        let _reactive_work = crate::reactive_render::WorkScope::settings(&records);
        self.layout.set_scale(scale);
        let snapshot = self.runner.state().live_settings.snapshot();
        let mut chrome = ShellChromeConfig::default();
        snapshot.apply_to(&mut chrome);
        let sheet = crate::ui::cambium_sheet(&chrome.appearance);
        self.layout
            .scene_scrolled(&mut self.dom.borrow_mut(), &sheet, w, h, &mut self.scroll)
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
        self.recompute_unsaved();
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }

    pub(crate) fn selector_point(
        &self,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        if !selector.matches_surface("settings") {
            return Ok(None);
        }
        self.inline_selector(selector)
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) {
        let snapshot = self.runner.state().live_settings.snapshot();
        let mut chrome = ShellChromeConfig::default();
        snapshot.apply_to(&mut chrome);
        let sheet = crate::ui::cambium_sheet(&chrome.appearance);
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            &sheet,
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        if self.start_member(x,y){return}
        if let Some(node) = hit {
            if self.result_attr(node, "data-group").is_some()
                || self.start_result_drag(node, x, y, w, h)
            {
                return;
            }
            let _: Vec<()> = self
                .runner
                .dispatch_click(node, cambium::PointerClick::at((x, y)));
            self.flush_editor_commands();
        }
    }

    pub(crate) fn reload_themes(&mut self) {
        self.runner.update(|state| {
            let reload = state.owner.as_ref().map(|owner| owner.reload_themes());
            commands::refresh_settings(state);
            state.status = match reload {
                Some(Err(error)) => format!("Could not reload themes: {error:?}"),
                _ => state.provider.appearance_notice(),
            };
        });
    }

    pub(crate) fn key(&mut self, event: cambium::KeyEvent) {
        let _: Vec<()> = self.runner.dispatch_key(event);
        self.flush_editor_commands();
    }

    pub(crate) fn focus_traverse(&mut self, forward: bool) {
        self.runner.focus_traverse(forward);
        self.reveal_focus();
    }

    pub(crate) fn blur(&mut self) {
        self.runner.set_focus(None);
    }

    #[cfg(test)]
    pub fn settings(&self) -> &ApplicationSettings {
        self.runner.state().provider.settings()
    }
}

#[cfg(test)]
#[path = "settings_pane/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "settings_pane/identity_tests.rs"]
mod identity_tests;

#[cfg(test)]
#[path = "settings_pane/focus_tests.rs"]
mod focus_tests;

#[cfg(test)]
#[path = "settings_pane/system_tests.rs"]
mod system_tests;

#[cfg(test)]
#[path = "settings_pane/commands_tests.rs"]
mod commands_tests;


#[cfg(test)]
#[path = "settings_pane/p3_tests.rs"]
mod p3_tests;

#[cfg(test)]
#[path = "settings_pane/reactive_tests.rs"]
mod reactive_tests;
