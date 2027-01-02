use inker::{PermissionDescriptor, PermissionState};
use kernel::graph::Graph;
use kernel::graph::apply::{self, GraphDelta, apply_graph_delta};
use netfetcher::CookieId;
use uuid::Uuid;

use super::*;
use crate::content::NodeContent;
use crate::content_classes::SITE_CLASS;
use crate::panes::{PaneKindId, kind};
use crate::session::site_settings::{NewWindows, SiteSettings};
use crate::session::web_facets::{origin_id, web_origin};

pub(crate) const ADDRESS_PREFIX: &str = "mere://site/";
pub(crate) const SECTION: &str = "sites";

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    List,
    Show(Option<String>),
    OpenWith {
        origin: String,
        viewer: Option<String>,
    },
    Zoom {
        origin: String,
        scale: Option<f32>,
    },
    NewWindows {
        origin: String,
        policy: NewWindows,
    },
    Filtering {
        origin: String,
        on: bool,
    },
    PutOnMap(String),
    Forget(String),
    Profile(ProfileEdit),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProfileEdit {
    Permission {
        origin: String,
        permission: PermissionDescriptor,
        state: PermissionState,
    },
    RemoveCookie {
        origin: String,
        engine: Option<String>,
        cookie: CookieId,
    },
    ForgetSite(String),
}

struct OpenPage {
    session: Uuid,
    address: String,
    viewer: Option<String>,
    scale: f32,
    unfiltered: bool,
}

fn web_engine(id: &str) -> bool {
    use document_session_api::engine_ids::{ENGINE_GENET_SCRIPTED, ENGINE_GENET_SCRIPTED_NOVA};
    use inker::routing::*;
    matches!(
        id,
        ENGINE_GENET_LIVERY
            | ENGINE_GENET_READER
            | ENGINE_GRAFT_SERVO
            | ENGINE_SCRYING_WEB
            | ENGINE_WELD_CHROMIUM
            | ENGINE_GENET_SCRIPTED
            | ENGINE_GENET_SCRIPTED_NOVA
    )
}

impl App {
    pub(crate) fn site_engines(&self) -> impl Iterator<Item = &crate::content::EngineDescriptor> {
        let engines = self.engine_inventory.iter();
        engines.filter(|engine| {
            web_engine(&engine.id)
                && self.engine_enablement.is_enabled(&engine.id)
                && engine.availability.is_selectable()
        })
    }

    pub(crate) fn page_or_site_viewer(&self, member: Uuid, address: &str) -> Option<String> {
        let own = self
            .browser
            .get(member)
            .and_then(|page| page.viewer_override.clone());
        own.filter(|id| self.engine_enablement.is_enabled(id))
            .or_else(|| {
                let viewer = self.browser.site_of(address)?.viewer.as_ref()?;
                let mut offered = self.site_engines();
                offered
                    .any(|engine| engine.id == *viewer)
                    .then(|| viewer.clone())
            })
    }

    pub(super) fn content_address(&self, session: Uuid) -> Option<&str> {
        self.member_address(self.surface_document(session))
            .or_else(|| Some(self.content.live_views.get(&session)?.address.as_str()))
    }

    pub(crate) fn page_scale(&self, session: Uuid) -> f32 {
        let own = match self.content.live_views.get(&session) {
            Some(view) => view.scale,
            None => {
                let page = self.browser.get(self.surface_document(session));
                page.and_then(|page| page.page_scale)
            },
        };
        own.or_else(|| self.browser.site_of(self.content_address(session)?)?.zoom)
            .unwrap_or(PAGE_ZOOM_DEFAULT)
    }

    pub(crate) fn new_windows(&self, session: Uuid) -> NewWindows {
        let site = self
            .content_address(session)
            .and_then(|address| self.browser.site_of(address));
        site.map(|site| site.new_windows).unwrap_or_default()
    }

    pub(crate) fn shown_site(&self) -> Option<&str> {
        self.shown_site.as_deref()
    }

    pub(crate) fn site_on_map(&self, origin: &str) -> bool {
        let site = origin_id(origin);
        self.graph_runtimes.graph_containing_member(site).is_some()
    }

    fn current_site(&self) -> Option<(Uuid, String)> {
        let (member, address) = self.browser_command_target()?;
        let address = address.strip_prefix(ADDRESS_PREFIX).unwrap_or(&address);
        Some((member, web_origin(address)?))
    }

    pub(super) fn site_rows(&self, rows: &mut Vec<(String, Action)>) {
        let Some((member, origin)) = self.current_site() else {
            return;
        };
        let site = self.browser.sites.get(&origin);
        let saved = site.and_then(|site| site.viewer.as_ref());
        let open_with = |viewer| {
            let origin = origin.clone();
            Action::Site(Command::OpenWith { origin, viewer })
        };
        if let Some(engine) = saved {
            let engine = crate::content::engine_label(engine);
            rows.push((format!("Forget {engine} for {origin}"), open_with(None)));
        }
        for engine in self
            .site_engines()
            .filter(|engine| Some(&engine.id) != saved)
        {
            let label = format!("Always open with {}: {origin}", engine.label);
            rows.push((label, open_with(Some(engine.id.clone()))));
        }
        let page = self.browser.get(member);
        if page.is_some_and(|page| page.viewer_override.is_some()) {
            let viewer = None;
            rows.push((
                "Use site default for this page".into(),
                Action::SetViewerOverride { member, viewer },
            ));
        }
        if self.filter_lists.any_on() {
            let on = site.is_some_and(|site| site.unfiltered);
            let label = match on {
                true => format!("Turn filter lists on: {origin}"),
                false => format!("Turn filter lists off: {origin}"),
            };
            let origin = origin.clone();
            rows.push((label, Action::Site(Command::Filtering { origin, on })));
        }
        rows.push((
            format!("Site settings: {origin}"),
            Action::Site(Command::Show(Some(origin))),
        ));
    }

    pub(super) fn site_command(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::List => {
                self.shown_site = None;
                self.reveal_settings(SECTION);
                vec![Effect::Redraw]
            },
            Command::Show(origin) => self.show_site(origin),
            Command::OpenWith { origin, viewer } => {
                let known = |id: &String| self.site_engines().any(|engine| engine.id == *id);
                if viewer.as_ref().is_some_and(|id| !known(id)) {
                    return Vec::new();
                }
                self.change_site(&origin, "engine", |site| site.viewer = viewer)
            },
            Command::Zoom { origin, scale } => {
                self.change_site(&origin, "zoom", |site| site.zoom = scale)
            },
            Command::NewWindows { origin, policy } => {
                self.change_site(&origin, "new-windows", |site| site.new_windows = policy)
            },
            Command::Filtering { origin, on } => {
                self.change_site(&origin, "filtering", |site| site.unfiltered = !on)
            },
            Command::PutOnMap(origin) => self.put_site_on_map(&origin),
            Command::Forget(origin) => {
                let forgotten = crate::history_page::forgotten::ForgottenSites::record_forget(
                    &self.data_root,
                    self.current_persona_id(),
                    &origin,
                    self.now_ms
                        .unwrap_or_else(crate::history_page::reader::now_epoch_ms),
                );
                if let Err(error) = forgotten {
                    tracing::warn!(%error, "a forgotten site was not written down");
                    self.reading.workbench_notice = Some(format!(
                        "The history page may still show {origin}. Forgetting it there could not be saved: {error}"
                    ));
                }
                let mut effects =
                    self.change_site(&origin, "settings", |site| *site = SiteSettings::default());
                effects.push(Effect::EditProfile(ProfileEdit::ForgetSite(origin)));
                self.request_history_refresh(true, &mut effects);
                effects
            },
            Command::Profile(edit) => vec![Effect::EditProfile(edit), Effect::Redraw],
        }
    }

    fn reveal_settings(&mut self, section: &'static str) {
        let settings = |content: &PaneContent| content.kind_id().as_str() == kind::SETTINGS;
        self.section_reveal = self
            .active_pane
            .filter(|pane| self.pane_content(*pane).is_some_and(settings))
            .map(|pane| (pane, section));
    }

    pub(super) fn show_settings(&mut self, section: &'static str) -> Vec<Effect> {
        self.reveal_settings(section);
        let mut effects = Vec::new();
        if self.section_reveal.is_none() {
            effects.extend(self.summon_pane(PaneKindId::new(kind::SETTINGS)));
            self.reveal_settings(section);
        }
        effects.push(Effect::Redraw);
        effects
    }

    fn show_site(&mut self, origin: Option<String>) -> Vec<Effect> {
        let origin = match origin {
            Some(address) => web_origin(&address),
            None => self.current_site().map(|(_, origin)| origin),
        };
        let Some(origin) = origin else {
            return vec![Effect::Redraw];
        };
        self.shown_site = Some(origin);
        self.show_settings(SECTION)
    }

    fn open_pages(&self, origin: &str) -> Vec<OpenPage> {
        let states = self.content.states();
        let open = states.filter(|(_, state)| state.can_open_again());
        open.filter_map(|(session, _)| {
            let address = self.content_address(session)?;
            (web_origin(address).as_deref() == Some(origin)).then(|| OpenPage {
                session,
                address: address.to_owned(),
                viewer: self.page_or_site_viewer(session, address),
                scale: self.page_scale(session),
                unfiltered: self.unfiltered_site(address),
            })
        })
        .collect()
    }

    fn change_site(
        &mut self,
        origin: &str,
        what: &'static str,
        edit: impl FnOnce(&mut SiteSettings),
    ) -> Vec<Effect> {
        let Some(origin) = web_origin(origin) else {
            return Vec::new();
        };
        let before = self.open_pages(&origin);
        self.browser.edit_site(&origin, edit);
        self.spare_sites();
        let mut effects = Vec::new();
        for (was, now) in before.into_iter().zip(self.open_pages(&origin)) {
            let node = now.session;
            let own = !self.content.live_views.contains_key(&node);
            if own && was.viewer != now.viewer {
                let viewer = now.viewer.unwrap_or_else(|| "auto".to_owned());
                self.events.push(AppEvent::ViewerChanged { node, viewer });
                effects.extend(self.respawn_content(node, now.address));
            } else if was.unfiltered != now.unfiltered {
                effects.extend(self.load_with_other_lists(node, now.address));
            } else if was.scale != now.scale {
                let scale = now.scale;
                effects.push(Effect::ScaleContent { node, scale });
            }
        }
        self.events.push(AppEvent::SiteEdited { what, origin });
        effects.extend([Effect::SaveSession, Effect::Redraw]);
        effects
    }

    fn put_site_on_map(&mut self, origin: &str) -> Vec<Effect> {
        let Some(origin) = web_origin(origin) else {
            return Vec::new();
        };
        let id = origin_id(&origin);
        let mut effects = Vec::new();
        if !self.site_on_map(&origin) {
            let shown = self
                .graph_command_pane()
                .and_then(|pane| self.graph_for_pane(pane));
            let graph = shown.unwrap_or_else(|| self.graph_runtimes.active_graph());
            let Some(save) = self.edit_map(graph, |graph| add_site(graph, id, &origin)) else {
                return vec![Effect::Redraw];
            };
            effects.push(save);
            let what = "on-map";
            self.events.push(AppEvent::SiteEdited { what, origin });
        }
        effects.extend(self.reveal_graph_member(id));
        effects
    }
}

fn add_site(graph: &mut Graph, id: Uuid, origin: &str) -> bool {
    let url = format!("{ADDRESS_PREFIX}{origin}");
    let key = apply::add_node(graph, Some(id), url, Default::default());
    let host = origin.split_once("://").map_or(origin, |(_, host)| host);
    let title = format!("{host} (site)");
    apply_graph_delta(graph, GraphDelta::SetNodeTitle { key, title });
    let (facet, value) = (periplus::CLASS_FACET.to_owned(), SITE_CLASS.into());
    apply_graph_delta(graph, GraphDelta::SetNodeFacet { key, facet, value });
    true
}

#[cfg(test)]
#[path = "sites/tests.rs"]
mod tests;
