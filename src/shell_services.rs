use std::collections::{BTreeMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::action::Action;
use crate::panes::{ChromeBlueprint, ChromeEdge, ChromePlacement, PaneContext, PaneId};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShellProviderId(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellProviderKind {
    Command,
    Navigation,
    Completion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellProviderRegistration {
    pub id: ShellProviderId,
    pub label: String,
    pub kinds: Vec<ShellProviderKind>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellProviderRegistry {
    providers: BTreeMap<ShellProviderId, ShellProviderRegistration>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OmnibarScope {
    #[default]
    Address,
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OmnibarConfig {
    pub placement: ChromePlacement,
    pub row_limit: usize,
    pub default_scope: OmnibarScope,
    pub enter_page: pandect::OmnibarEnter,
    pub enter_map: pandect::OmnibarEnter,
    pub search: Option<String>,
    pub search_template: Option<String>,
    pub context_width: u32,
    pub context_rows: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellbarConfig {
    pub placement: ChromePlacement,
    pub visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
    HcLight,
    HcDark,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppearanceConfig {
    pub theme_id: Option<String>,
    pub theme_mode: ThemeMode,
    pub page_colors: bool,
    pub reader_colors: pandect::ReaderColors,
    pub gpu_map: bool,
    pub adaptive_map_detail: bool,
    pub document_palettes: std::sync::Arc<DocumentPalettes>,
    pub ui_zoom: f32,
    pub theme_presentation: Option<tabard::ThemePresentation>,
    pub theme_typography: tabard::Typography,
    pub interface_font_properties: String,
    pub preferences: cambium::preferences::AppPreferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TranscriptRetention {
    pub max_entries: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellChromeConfig {
    pub layout: crate::chrome_layout::ChromeLayout,
    pub omnibar: OmnibarConfig,
    pub history_page: pandect::HistoryPageSettings,
    pub browser_chords: BrowserChords,
    pub shellbar: ShellbarConfig,
    pub appearance: AppearanceConfig,
    pub titlebar_insets: BTreeMap<usize, cambium_rootstock::TitlebarInsets>,
    pub layout_scales: BTreeMap<usize, f32>,
    pub transcript_placement: ChromePlacement,
    pub transcript_retention: TranscriptRetention,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextSnapshot {
    pub pane: Option<PaneId>,
    pub context: PaneContext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShellEntryId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellInput {
    Omnibar(String),
    Redacted {
        label: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShellIntent {
    SelectNode { url: String },
    Navigate { url: String },
    Command { label: String, action: Action },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellOutcome {
    Pending,
    #[cfg(feature = "authoring")]
    Compound {
        note: Box<ShellOutcome>,
        link: authoring_host::Outcome<(), String>,
    },
    #[cfg(feature = "authoring")]
    Unattempted,
    #[cfg(feature = "authoring")]
    SavedWithoutCitation { revision: String },
    #[cfg(feature = "authoring")]
    AppendPresent { revision: String },
    #[cfg(feature = "authoring")]
    SavedWithoutContinuity { revision: String },
    #[cfg(feature = "authoring")]
    Unconfirmed,
    #[cfg(feature = "authoring")]
    Cancelled,
    Completed { summary: String },
    Rejected { message: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntryPrivacy {
    #[default]
    Ordinary,
    Redacted,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellEntry {
    pub id: ShellEntryId,
    pub input: ShellInput,
    pub resolved_intent: ShellIntent,
    pub target: ContextSnapshot,
    pub outcome: ShellOutcome,
    pub timestamp_ms: u64,
    pub privacy: EntryPrivacy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellReplay {
    pub input: ShellInput,
    pub intent: ShellIntent,
    pub target: ContextSnapshot,
    pub privacy: EntryPrivacy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellTranscript {
    next_id: u64,
    retention: TranscriptRetention,
    entries: VecDeque<ShellEntry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellServices {
    chrome: ShellChromeConfig,
    providers: ShellProviderRegistry,
    transcript: ShellTranscript,
    omnibar_context: Option<ContextSnapshot>,
    requested_context: Option<ContextSnapshot>,
}

#[cfg(test)]
#[path = "shell_services/tests.rs"]
mod tests;

#[path = "shell_services/browser_chords.rs"]
mod browser_chords;
pub use browser_chords::{BrowserChords, BrowserCommand, ChordKey, KeyChord, NamedChordKey};
#[path = "shell_services/appearance_config_tabard_mode.rs"]
mod appearance_config_tabard_mode;
mod document_palettes;
pub use document_palettes::DocumentPalettes;
#[path = "shell_services/impl_default_for_appearance_config.rs"]
mod impl_default_for_appearance_config;
#[path = "shell_services/impl_default_for_omnibar_config.rs"]
mod impl_default_for_omnibar_config;
#[path = "shell_services/impl_default_for_shell_chrome_config.rs"]
mod impl_default_for_shell_chrome_config;
#[path = "shell_services/impl_default_for_shell_services.rs"]
mod impl_default_for_shell_services;
#[path = "shell_services/impl_default_for_shell_transcript.rs"]
mod impl_default_for_shell_transcript;
#[path = "shell_services/impl_default_for_shellbar_config.rs"]
mod impl_default_for_shellbar_config;
#[path = "shell_services/impl_default_for_transcript_retention.rs"]
mod impl_default_for_transcript_retention;
#[path = "shell_services/now_millis.rs"]
mod now_millis;
#[path = "shell_services/shell_chrome_config_layout_scale.rs"]
mod shell_chrome_config_layout_scale;
#[path = "shell_services/shell_provider_id_new.rs"]
mod shell_provider_id_new;
#[path = "shell_services/shell_provider_registry_register.rs"]
mod shell_provider_registry_register;
#[path = "shell_services/shell_services_chrome.rs"]
mod shell_services_chrome;
#[path = "shell_services/shell_transcript_entries.rs"]
mod shell_transcript_entries;
#[path = "shell_services/theme_mode_from_setting.rs"]
mod theme_mode_from_setting;
use now_millis::now_millis;
