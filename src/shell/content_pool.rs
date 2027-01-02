use super::reading_edge::{lanes_anchor, lanes_preferences};
use crate::surface::{Surface, SurfaceId};
use netrender::Scene;
use pelt_core::{PeltContent, PeltControllerPool};
use std::sync::Arc;

mod colors;
pub(super) use colors::PlacementColors;

const READING_SYMBOL_FONT: &[u8] = include_bytes!("../../assets/NotoSansMath-Regular.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ContentKey {
    Node(uuid::Uuid),
    Live {
        node: uuid::Uuid,
        view: uuid::Uuid,
    },
    Reader {
        node: uuid::Uuid,
        appearance: SurfaceId,
    },
}

impl ContentKey {
    pub(super) fn member(self) -> uuid::Uuid {
        match self {
            Self::Node(node) | Self::Live { node, .. } | Self::Reader { node, .. } => node,
        }
    }

    pub(super) fn session(self) -> uuid::Uuid {
        match self {
            Self::Live { view, .. } => view,
            _ => self.member(),
        }
    }
}

pub(super) struct HostPlacement {
    pub surface: Surface,
    pub window: u64,
    pub focused: bool,
    pub scale_factor: f32,
    pub reading_preferences: tabard::ReadingPreferences,
    pub reading_anchor: Option<tabard::ReadingAnchor>,
    pub color_mode: mere_document_lanes::ModeProfile,
    pub colors: Arc<PlacementColors>,
}

impl HostPlacement {
    pub(super) fn for_focus(
        surface: Surface,
        window: u64,
        active: bool,
        focus: crate::surface::FocusTarget,
        scale: f64,
    ) -> Self {
        Self::at(
            surface,
            window,
            active
                && matches!(focus, crate::surface::FocusTarget::Content { node, appearance }
                if surface.kind == crate::surface::SurfaceKind::Content(node) && surface.id == appearance),
            scale,
        )
    }

    pub(super) fn at(surface: Surface, window: u64, focused: bool, scale: f64) -> Self {
        Self {
            surface,
            window,
            focused,
            scale_factor: crate::ui::clean_scale(scale as f32),
            reading_preferences: Default::default(),
            reading_anchor: None,
            color_mode: mere_document_lanes::ModeProfile::LIGHT,
            colors: PlacementColors::default_shared(),
        }
    }
}

#[derive(Default)]
pub(crate) struct NodeDocuments {
    pub(super) carried: super::page_flip::CarriedPages,
    pub(super) hosted: std::collections::HashMap<uuid::Uuid, super::hosted::HostState>,
    live_views: std::collections::HashMap<uuid::Uuid, uuid::Uuid>,
    pub(super) visible_views: std::collections::HashMap<SurfaceId, uuid::Uuid>,
    #[cfg(feature = "scripted-webgl")]
    pub(super) window_returns: std::collections::HashMap<uuid::Uuid, (ContentKey, pelt_core::PeltSessionIdentity)>,
    #[cfg(feature = "scripted-webgl")]
    pub(super) window_policies: std::collections::HashMap<uuid::Uuid, (pelt_core::PeltSessionIdentity, std::rc::Rc<super::opened_windows::Policy>)>,
    admissions: std::collections::HashMap<uuid::Uuid, uuid::Uuid>,
    pub(super) cue_cursors: std::collections::HashMap<uuid::Uuid, inker::CursorShape>,
    pub(super) pool: PeltControllerPool<ContentKey, SurfaceId, Scene>,
}

impl NodeDocuments {
    pub(super) fn admission(&self, node: uuid::Uuid) -> Option<uuid::Uuid> {
        self.admissions.get(&node).copied()
    }

    pub(super) fn key(&self, id: uuid::Uuid) -> ContentKey {
        match self.live_views.get(&id) {
            Some(&node) => ContentKey::Live { node, view: id },
            None => ContentKey::Node(id),
        }
    }

    pub(super) fn surface_session(&self, node: uuid::Uuid, appearance: SurfaceId) -> uuid::Uuid {
        self.visible_views.get(&appearance).copied().unwrap_or(node)
    }

    pub(super) fn surface_key(&self, node: uuid::Uuid, appearance: SurfaceId) -> ContentKey {
        self.visible_views
            .get(&appearance)
            .map_or(ContentKey::Node(node), |&view| ContentKey::Live { node, view })
    }

    pub(super) fn insert_live_view(
        &mut self,
        node: uuid::Uuid,
        view: uuid::Uuid,
        content: PeltContent<Scene>,
    ) {
        self.live_views.insert(view, node);
        self.insert(view, content);
    }

    pub fn get(&self, node: &uuid::Uuid) -> Option<&PeltContent<Scene>> {
        self.pool.content(&self.key(*node))
    }
    pub fn get_mut(&mut self, node: &uuid::Uuid) -> Option<&mut PeltContent<Scene>> {
        self.pool.content_mut(&self.key(*node))
    }
    pub fn contains_key(&self, node: &uuid::Uuid) -> bool {
        self.get(node).is_some()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&uuid::Uuid, &PeltContent<Scene>)> {
        self.pool.iter().filter_map(|(key, content)| match key {
            ContentKey::Node(node) | ContentKey::Live { view: node, .. } => Some((node, content)),
            _ => None,
        })
    }
    pub fn values(&self) -> impl Iterator<Item = &PeltContent<Scene>> {
        self.iter().map(|(_, content)| content)
    }
    pub fn insert(
        &mut self,
        node: uuid::Uuid,
        content: PeltContent<Scene>,
    ) -> Option<PeltContent<Scene>> {
        self.hosted.remove(&node);
        #[cfg(feature = "scripted-webgl")]
        self.window_returns.remove(&node);
        self.clear_appearances(node);
        self.cue_cursors.remove(&node);
        self.admissions.insert(node, uuid::Uuid::new_v4());
        let mut old = self.pool.insert(self.key(node), content);
        if let Some(surface) = old.as_mut().and_then(PeltContent::cue_surface_mut) {
            let _ = surface.retire();
        }
        old
    }
    pub fn remove(&mut self, node: &uuid::Uuid) -> Option<PeltContent<Scene>> {
        self.hosted.remove(node);
        self.clear_appearances(*node);
        self.admissions.remove(node);
        #[cfg(feature = "scripted-webgl")]
        self.window_policies.remove(node);
        #[cfg(feature = "scripted-webgl")]
        self.window_returns.remove(node);
        self.cue_cursors.remove(node);
        let mut old = self.pool.remove_content(&self.key(*node));
        self.live_views.remove(node);
        if let Some(surface) = old.as_mut().and_then(PeltContent::cue_surface_mut) {
            let _ = surface.retire();
        }
        old
    }
    pub fn clear(&mut self) {
        self.hosted.clear();
        self.live_views.clear();
        self.visible_views.clear();
        self.admissions.clear();
        #[cfg(feature = "scripted-webgl")]
        self.window_policies.clear();
        #[cfg(feature = "scripted-webgl")]
        self.window_returns.clear();
        self.cue_cursors.clear();
        let keys: Vec<_> = self.pool.keys().copied().collect();
        for key in keys {
            if let Some(mut content) = self.pool.remove_content(&key)
                && let Some(surface) = content.cue_surface_mut()
            {
                let _ = surface.retire();
            }
        }
    }
    pub fn retain(&mut self, mut keep: impl FnMut(&uuid::Uuid, &PeltContent<Scene>) -> bool) {
        let removed: Vec<_> = self
            .iter()
            .filter_map(|(node, content)| (!keep(node, content)).then_some(*node))
            .collect();
        for node in removed {
            self.remove(&node);
        }
    }
    pub(super) fn retain_appearances(
        &mut self,
        mut keep: impl FnMut(uuid::Uuid, SurfaceId) -> bool,
    ) {
        let removed: Vec<_> = self
            .pool
            .keys()
            .filter_map(|key| match *key {
                ContentKey::Reader { node, appearance } if !keep(node, appearance) => Some(*key),
                _ => None,
            })
            .collect();
        for key in removed {
            if let Some(mut content) = self.pool.remove_content(&key)
                && let Some(surface) = content.cue_surface_mut()
            {
                let _ = surface.retire();
            }
        }
    }
    pub(super) fn clear_appearances(&mut self, node: uuid::Uuid) {
        self.retain_appearances(|known, _| known != node);
    }
    pub(super) fn appearance(
        &self,
        node: uuid::Uuid,
        appearance: SurfaceId,
    ) -> Option<&PeltContent<Scene>> {
        if let Some(&view) = self.visible_views.get(&appearance) {
            return self.pool.content(&ContentKey::Live { node, view });
        }
        self.pool
            .content(&ContentKey::Reader { node, appearance })
            .or_else(|| self.get(&node))
    }
    pub(super) fn sync_placements(
        &mut self,
        placements: Vec<HostPlacement>,
        engines: Arc<inker::SessionRegistry<Scene>>,
        surface_engines: Arc<inker::SurfaceEngineRegistry>,
        epoch: std::time::Instant,
    ) {
        let mut arranged = Vec::new();
        for host in placements {
            let crate::surface::SurfaceKind::Content(node) = host.surface.kind else {
                continue;
            };
            let view = self.visible_views.get(&host.surface.id).copied();
            let shown = view.map_or(ContentKey::Node(node), |view| ContentKey::Live { node, view });
            let Some(canonical) = self.pool.content(&shown) else {
                continue;
            };
            let mut key = ContentKey::Node(node);
            if view.is_some() {
                key = shown;
            } else if let Some(controller) = canonical.document() {
                let reader = controller
                    .session()
                    .as_any_ref()
                    .downcast_ref::<mere_document_lanes::ReaderDocumentSession>();
                let portable = controller
                    .session()
                    .as_any_ref()
                    .downcast_ref::<mere_document_lanes::SmolwebDocumentSession>();
                let source = reader
                    .map(|reader| reader.source_document())
                    .or_else(|| portable.map(|doc| doc.document().source_document()));
                if let Some(source) = source {
                    key = ContentKey::Reader {
                        node,
                        appearance: host.surface.id,
                    };
                    let current = self.pool.content(&key).and_then(PeltContent::document).is_some_and(|retained| {
                        let session=retained.session().as_any_ref();
                        let retained_source = session.downcast_ref::<mere_document_lanes::ReaderDocumentSession>().map(|r|r.source_document())
                            .or_else(|| session.downcast_ref::<mere_document_lanes::SmolwebDocumentSession>().map(|d|d.document().source_document()));
                        retained_source.is_some_and(|retained|Arc::ptr_eq(&source,&retained))
                    });
                    if !current {
                        let session: Box<dyn inker::DocumentSession<Scene>> =
                            if let Some(reader) = reader {
                                let mut appearance = reader.new_appearance((1, 1));
                                if let Some(anchor) = host.reading_anchor.clone() {
                                    appearance.restore_reading_anchor(lanes_anchor(anchor));
                                }
                                appearance.set_fonts(vec![READING_SYMBOL_FONT.to_vec()]);
                                appearance.set_font_family("serif, sans-serif, \"Noto Sans Math\"");
                                Box::new(appearance)
                            } else {
                                let mut appearance = portable.unwrap().new_appearance((1, 1));
                                if let Some(anchor) = host.reading_anchor.clone() {
                                    appearance
                                        .document_mut()
                                        .restore_reading_anchor(lanes_anchor(anchor));
                                }
                                Box::new(appearance)
                            };
                        let config = pelt_core::PeltControllerConfig::from_request(
                            controller.engine_id(),
                            controller.request().clone(),
                        )
                        .with_host_history();
                        let route = canonical.route().clone();
                        let controller = pelt_core::PeltController::from_session_shared(
                            engines.clone(),
                            surface_engines.clone(),
                            config,
                            super::ShellClock(epoch),
                            session,
                        );
                        self.pool
                            .insert(key, PeltContent::from_controller(controller, route));
                    }
                }
            }
            self.sync_appearance(&key, &host);
            let (r, scale) = (host.surface.rect, host.scale_factor);
            arranged.push((
                host.surface.id,
                pelt_core::PeltPlacement {
                    content: key,
                    window: host.window,
                    rect: pelt_core::WorkspaceRect::new(
                        r.x / scale,
                        r.y / scale,
                        r.w / scale,
                        r.h / scale,
                    ),
                    visible: true,
                    focused: host.focused,
                    scale_factor: host.scale_factor,
                },
            ));
        }
        self.sync_hosted(&arranged);
        self.pool.set_placements(arranged);
    }
}

pub(super) fn pump_document_turn<T>(
    host: &mut T,
    mut request_redraws: impl FnMut(&T),
    pump: impl FnOnce(&mut T),
) {
    request_redraws(host);
    pump(host);
    request_redraws(host);
}

pub(super) struct DocumentClock {
    clock: super::surface_poll::SurfacePollClock,
    pending: bool,
    timers: Vec<(pelt_core::PeltDocumentWork<ContentKey>, std::time::Instant)>,
}
impl DocumentClock {
    pub(super) fn new(interval: std::time::Duration) -> Self {
        Self {
            clock: super::surface_poll::SurfacePollClock::new(interval),
            pending: false,
            timers: Vec::new(),
        }
    }
    pub(super) fn observe(&mut self, pending: bool) {
        self.pending = pending;
    }
    pub(super) fn observe_work(
        &mut self,
        pending: bool,
        work: impl IntoIterator<Item = pelt_core::PeltDocumentWork<ContentKey>>,
        pump_started: std::time::Instant,
    ) {
        let work: Vec<_> = work.into_iter().collect();
        self.observe(
            pending
                || work
                    .iter()
                    .any(|work| work.work.microtasks || work.work.external),
        );
        self.timers = work
            .into_iter()
            .filter_map(|observation| {
                let delay = observation.work.timer?;
                let deadline = inker::session_engine::SessionPendingWork::timer(delay)
                    .next_wake(pump_started)?;
                Some((observation, deadline))
            })
            .collect();
    }
    pub(super) fn due_work(
        &self,
        now: std::time::Instant,
    ) -> Vec<pelt_core::PeltDocumentWork<ContentKey>> {
        self.timers
            .iter()
            .filter(|(_, deadline)| *deadline <= now)
            .map(|(work, _)| work.clone())
            .collect()
    }
    pub(super) fn deadline(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        self.clock
            .deadline(self.pending, now)
            .into_iter()
            .chain(self.timers.iter().map(|(_, deadline)| *deadline))
            .min()
    }
    pub(super) fn poll_due(&mut self, now: std::time::Instant) -> bool {
        self.clock.poll_due(self.pending, now)
            || self.timers.iter().any(|(_, deadline)| *deadline <= now)
    }
}

#[cfg(test)]
#[path = "content_pool/tests.rs"]
mod tests;
