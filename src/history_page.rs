use std::path::Path;

use pandect::{HistoryPageSettings, HistorySessions, NewTileOpens};
use uuid::Uuid;

use crate::panes::{PaneId, SessionId};
use crate::surface::FocusTarget;

pub(crate) mod digest;
pub(crate) mod forgotten;
pub(crate) mod input;
pub(crate) mod reader;
pub(crate) mod trail;
pub(crate) mod view;
pub(crate) mod worker;

#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unfinished_tests;

pub const DEFAULT_LIST_ROWS: usize = 6;
pub const DEFAULT_TRAIL_PAGES: usize = 12;
pub const DEFAULT_UNFINISHED_PERCENT: u8 = 90;
pub const MIN_VISITS_TO_KEEP_COMING_BACK: usize = 2;
pub const OMIT_TRAIL_FROM_KEEP_COMING_BACK: bool = true;

pub(crate) const MAX_LIST_ROWS: usize = 50;
pub(crate) const MAX_TRAIL_PAGES: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveHistoryConfig {
    pub open: NewTileOpens,
    pub sessions: HistorySessions,
    pub address_bar: bool,
    pub last_trail: bool,
    pub unfinished: bool,
    pub keep_coming_back: bool,
    pub list_rows: usize,
    pub trail_pages: usize,
    pub unfinished_percent: u8,
}

impl EffectiveHistoryConfig {
    pub fn from_settings(settings: &HistoryPageSettings) -> Self {
        Self {
            open: settings.open,
            sessions: settings.sessions,
            address_bar: settings.address_bar,
            last_trail: settings.last_trail,
            unfinished: settings.unfinished,
            keep_coming_back: settings.keep_coming_back,
            list_rows: settings
                .list_rows
                .unwrap_or(DEFAULT_LIST_ROWS)
                .clamp(1, MAX_LIST_ROWS),
            trail_pages: settings
                .trail_pages
                .unwrap_or(DEFAULT_TRAIL_PAGES)
                .clamp(1, MAX_TRAIL_PAGES),
            unfinished_percent: settings
                .unfinished_percent
                .unwrap_or(DEFAULT_UNFINISHED_PERCENT)
                .clamp(10, 99),
        }
    }

    pub fn all_sections_off(&self) -> bool {
        !self.address_bar && !self.last_trail && !self.unfinished && !self.keep_coming_back
    }

    pub fn has_body_sections(&self) -> bool {
        self.last_trail || self.unfinished || self.keep_coming_back
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnfinishedTarget {
    pub session: SessionId,
    pub member: Uuid,
    pub url: String,
    pub anchor: Option<tabard::ReadingAnchor>,
    pub scroll_y: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HistoryPageAction {
    Close,
    SetSessions(HistorySessions),
    OpenAddress(String),
    OpenUnfinished(UnfinishedTarget),
    MarkDone { session: SessionId, url: String },
    OpenSession(SessionId),
    StepFocus(isize),
    ActivateFocused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailNodeView {
    pub title: String,
    pub site: String,
    pub url: String,
    pub is_current: bool,
    pub came_from: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailListEntry {
    pub title: String,
    pub site: String,
    pub url: String,
    pub is_current: bool,
    pub came_from: Option<String>,
    pub position: usize,
}

impl TrailListEntry {
    pub fn accessible_label(&self) -> String {
        let current = if self.is_current { " (current page)" } else { "" };
        match &self.came_from {
            Some(parent) => format!("{}{current}, from {parent}", self.title),
            None => format!("{}{current}", self.title),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnTrail {
    pub hidden_earlier: usize,
    pub columns: Vec<Vec<TrailNodeView>>,
    pub visit_order: Vec<TrailListEntry>,
    pub foreign_session: Option<(SessionId, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnfinishedRow {
    pub session: SessionId,
    pub foreign_session: Option<String>,
    pub member: Uuid,
    pub title: String,
    pub site: String,
    pub url: String,
    pub percent: u8,
    pub anchor: Option<tabard::ReadingAnchor>,
    pub scroll_y: Option<f32>,
}

impl UnfinishedRow {
    pub fn target(&self) -> UnfinishedTarget {
        UnfinishedTarget {
            session: self.session,
            member: self.member,
            url: self.url.clone(),
            anchor: self.anchor.clone(),
            scroll_y: self.scroll_y,
        }
    }

    pub fn done(&self) -> HistoryPageAction {
        HistoryPageAction::MarkDone {
            session: self.session,
            url: self.url.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecurringRow {
    pub title: String,
    pub site: String,
    pub url: String,
    pub score: f64,
    pub foreign_session: Option<(SessionId, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryPageModel {
    pub scope: HistorySessions,
    pub last_trail: Option<DrawnTrail>,
    pub unfinished: Vec<UnfinishedRow>,
    pub keep_coming_back: Vec<RecurringRow>,
    pub unreadable_sessions: usize,
    pub forgotten_sites_error: Option<String>,
}

impl HistoryPageModel {
    pub fn has_shown_rows(&self, config: &EffectiveHistoryConfig) -> bool {
        (config.last_trail && self.last_trail.is_some())
            || (config.unfinished && !self.unfinished.is_empty())
            || (config.keep_coming_back && !self.keep_coming_back.is_empty())
    }

    pub fn unreadable_notice(&self) -> Option<String> {
        match self.unreadable_sessions {
            0 => None,
            1 => Some("1 session could not be read".into()),
            n => Some(format!("{n} sessions could not be read")),
        }
    }

    pub fn notices(&self) -> Vec<String> {
        let forgotten = self.forgotten_sites_error.as_ref().map(|error| {
            format!("The list of forgotten sites could not be used, so their pages may show here: {error}")
        });
        self.unreadable_notice().into_iter().chain(forgotten).collect()
    }

    pub fn interactive_actions(&self, config: &EffectiveHistoryConfig) -> Vec<HistoryPageAction> {
        if config.all_sections_off() {
            return Vec::new();
        }
        let mut actions = vec![
            HistoryPageAction::SetSessions(HistorySessions::All),
            HistoryPageAction::SetSessions(HistorySessions::Current),
        ];
        if config.last_trail
            && let Some(trail) = &self.last_trail
        {
            if let Some((session, _)) = &trail.foreign_session {
                actions.push(HistoryPageAction::OpenSession(*session));
            }
            for col in &trail.columns {
                for item in col {
                    actions.push(HistoryPageAction::OpenAddress(item.url.clone()));
                }
            }
        }
        if config.unfinished {
            for row in &self.unfinished {
                actions.push(HistoryPageAction::OpenUnfinished(row.target()));
                actions.push(row.done());
                if row.foreign_session.is_some() {
                    actions.push(HistoryPageAction::OpenSession(row.session));
                }
            }
        }
        if config.keep_coming_back {
            for row in &self.keep_coming_back {
                actions.push(HistoryPageAction::OpenAddress(row.url.clone()));
                if let Some((session, _)) = &row.foreign_session {
                    actions.push(HistoryPageAction::OpenSession(*session));
                }
            }
        }
        actions
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryPageState {
    pub open: bool,
    pub return_focus: Option<FocusTarget>,
    pub return_active_pane: Option<Option<PaneId>>,
    pub generation: u64,
    pub loading: bool,
    pub asked: bool,
    pub followed: Option<EffectiveHistoryConfig>,
    pub model: HistoryPageModel,
    pub pending_model: Option<HistoryPageModel>,
    pub pointer_inside: bool,
    pub focused_control: Option<usize>,
}

impl HistoryPageState {
    pub fn close(&mut self) -> (Option<FocusTarget>, Option<Option<PaneId>>) {
        self.open = false;
        self.loading = false;
        self.asked = false;
        self.model = HistoryPageModel::default();
        self.pending_model = None;
        self.pointer_inside = false;
        self.focused_control = None;
        (self.return_focus.take(), self.return_active_pane.take())
    }

    pub fn set_pointer_inside(&mut self, inside: bool) -> bool {
        self.pointer_inside = inside;
        if !inside
            && let Some(next) = self.pending_model.take()
        {
            self.model = next;
            return true;
        }
        false
    }
}

pub(crate) fn fallback_title(url: &str) -> String {
    let short = incipit::trail::short_url(url);
    if short.trim().is_empty() {
        url.to_owned()
    } else {
        short
    }
}

pub(crate) fn site_label(url: &str) -> String {
    if let Ok(parsed) = url::Url::parse(url) {
        if let Some(host) = parsed.host_str()
            && !host.is_empty()
        {
            return host.strip_prefix("www.").unwrap_or(host).to_owned();
        }
        let scheme = parsed.scheme();
        if !scheme.is_empty() {
            return scheme.to_owned();
        }
    }
    Path::new(url)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(url)
        .to_owned()
}
