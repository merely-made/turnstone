use std::sync::Arc;

use inker::DocumentSession;

use crate::surface::{Rect, SurfaceId, SurfaceKind};

use super::{NodeSessions, Shell};
use super::reading_edge::{tabard_anchor, tabard_preferences};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReaderAppearanceRole {
    Inset,
    Workbench,
    Duplicate,
    Tile,
    Unknown,
}

impl ReaderAppearanceRole {
    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "inset" => Some(Self::Inset),
            "workbench" => Some(Self::Workbench),
            "duplicate" => Some(Self::Duplicate),
            "tile" => Some(Self::Tile),
            _ => None,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Inset => "inset",
            Self::Workbench => "workbench",
            Self::Duplicate => "duplicate",
            Self::Tile => "tile",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ReaderAppearanceObservation {
    pub(super) id: SurfaceId,
    pub(super) role: ReaderAppearanceRole,
    pub(super) rect: Rect,
    pub(super) viewport: (u32, u32),
    pub(super) scroll_y: f32,
    pub(super) layout_scale: f32,
    pub(super) reading_preferences: tabard::ReadingPreferences,
    pub(super) source_group: usize,
}

impl Shell {
    pub(super) fn retain_reading_positions(&mut self) {
        if self.app.reading.load_error.is_some() {
            return;
        }
        let panes: Vec<_> = self
            .app
            .frisket
            .iter_leaves()
            .chain(
                self.app
                    .lenses
                    .iter()
                    .flatten()
                    .flat_map(|layout| layout.iter_leaves()),
            )
            .filter(|(_, kind, _)| matches!(kind, crate::panes::PaneContent::Workbench | crate::panes::PaneContent::Tile(_)))
            .map(|(pane, _, _)| pane)
            .collect();
        let mut excerpts = std::collections::BTreeMap::new();
        for (node, content) in self.content_sessions.iter() {
            if let Some(controller) = content.document() {
                let session = controller.session().as_any_ref();
                let document = session
                    .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
                    .map(|r| r.source_document())
                    .or_else(|| {
                        session
                            .downcast_ref::<mere_document_lanes::SmolwebDocumentSession>()
                            .map(|d| d.document().source_document())
                    });
                if let Some(excerpt) =
                    document.and_then(|doc| mere_document_lanes::reading_excerpt(&doc))
                {
                    excerpts.insert(*node, excerpt);
                }
            }
        }
        self.app.reading.excerpts = excerpts;
        let reopen_threshold =
            f32::from(self.app.effective_history_config().unfinished_percent) / 100.0;
        let plan = self.surface_plan();
        let layout_scale = self.app.shell_chrome_config().layout_scale(0).max(0.01);
        let mut changed = false;
        for key in self
            .content_sessions
            .pool
            .keys()
            .copied()
            .collect::<Vec<_>>()
        {
            let super::content_pool::ContentKey::Reader { node, appearance } = key else {
                continue;
            };
            let target = panes.iter().find_map(|&pane| {
                self.app.read_target_for_appearance(pane, node, appearance)
            });
            let Some(target) = target else {
                continue;
            };
            let Some(session) = self
                .content_sessions
                .pool
                .content_mut(&key)
                .and_then(pelt_core::PeltContent::document_mut)
                .map(|c| c.session_mut().as_any())
            else {
                continue;
            };
            let (anchor, metrics) = if let Some(r) =
                session.downcast_mut::<mere_document_lanes::ReaderDocumentSession>()
            {
                let (vw, vh) = r.viewport();
                let ch = if vw > 0 && vh > 0 {
                    r.content_height(vw, vh) as f32
                } else {
                    0.0
                };
                (
                    r.reading_anchor().map(tabard_anchor),
                    Some((vh, r.scroll_y(), ch)),
                )
            } else if let Some(d) =
                session.downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
            {
                let (vw, vh) = plan
                    .iter()
                    .find(|s| s.id == appearance && s.kind == SurfaceKind::Content(node))
                    .map(|s| {
                        (
                            (s.rect.w / layout_scale).round().max(1.0) as u32,
                            (s.rect.h / layout_scale).round().max(1.0) as u32,
                        )
                    })
                    .unwrap_or((self.width.max(1), self.height.max(1)));
                let ch = if vw > 0 && vh > 0 {
                    d.content_height(vw, vh) as f32
                } else {
                    0.0
                };
                (
                    d.document().reading_anchor().map(tabard_anchor),
                    Some((vh, d.document().scroll_y(), ch)),
                )
            } else {
                (None, None)
            };
            let mut anchor_moved = false;
            if let Some(anchor) = anchor {
                changed |= self.app.retain_scope_anchor(target, &anchor);
                if let Some(trail) = self.app.reading.trails.get_mut(&target) {
                    if trail.current().is_some_and(|visit| visit.member == node)
                        && trail.current_anchor() != Some(&anchor)
                    {
                        trail.anchor_current(anchor.clone());
                        changed = true;
                    }
                }
                if self.app.reading.anchors.get(&target) != Some(&anchor) {
                    self.app.reading.anchors.insert(target, anchor);
                    anchor_moved = true;
                    changed = true;
                }
            }
            if let Some((vh, scroll_y, content_h)) = metrics {
                let vh_f = vh as f32;
                let has_existing = self.app.reading.progress.contains_key(&target);
                if vh > 0 && content_h > vh_f && (scroll_y > 0.5 || has_existing) {
                    let prev_y = self
                        .app
                        .reading
                        .progress
                        .get(&target)
                        .and_then(|p| p.scroll_y)
                        .unwrap_or(0.0);
                    let moved =
                        (anchor_moved || (scroll_y - prev_y).abs() > 1.0) && scroll_y > 0.5;
                    let reached = (scroll_y + vh_f) / content_h;
                    changed |= self.app.reading.record_progress(
                        target,
                        reached,
                        Some(scroll_y),
                        moved,
                        reopen_threshold,
                    );
                }
            }
        }
        for surface in &plan {
            let SurfaceKind::Content(node) = surface.kind else {
                continue;
            };
            let target = panes
                .iter()
                .find_map(|&pane| {
                    self.app
                        .read_target_for_appearance(pane, node, surface.id)
                })
                .or_else(|| {
                    self.app
                        .reading
                        .active
                        .values()
                        .find(|t| t.member == node)
                        .copied()
                });
            let Some(target) = target else {
                continue;
            };
            let vw = (surface.rect.w / layout_scale).round().max(1.0) as u32;
            let vh = (surface.rect.h / layout_scale).round().max(1.0) as u32;
            let vh_f = vh as f32;
            let pending_restore = self.app.reading.pending_scroll_restore.get(&node).copied();
            let session_key = self.content_sessions.surface_session(node, surface.id);
            let sampled = self.content_sessions.session_mut(&session_key).and_then(|session| {
                let livery = session
                    .as_any()
                    .downcast_mut::<genet_documents::LiveryDocumentSession>()?;
                let content_h = livery.content_height(vw, vh) as f32;
                let mut restored = false;
                if let Some(restore_y) = pending_restore
                    && content_h > vh_f
                {
                    livery.scroll_to(restore_y);
                    restored = true;
                }
                let zoom = livery.page_zoom().max(0.01);
                let scroll_y = livery
                    .document()
                    .with_authoring_geometry(|f| f.scroll.1 * zoom)
                    .unwrap_or(0.0);
                Some((content_h, scroll_y, restored))
            });
            if let Some((content_h, scroll_y, restored)) = sampled {
                if restored {
                    self.app.reading.pending_scroll_restore.remove(&node);
                }
                let has_existing = self.app.reading.progress.contains_key(&target);
                if vh > 0 && content_h > vh_f && (scroll_y > 0.5 || has_existing) {
                    let prev_y = self
                        .app
                        .reading
                        .progress
                        .get(&target)
                        .and_then(|p| p.scroll_y)
                        .unwrap_or(0.0);
                    let moved = !restored && (scroll_y - prev_y).abs() > 1.0 && scroll_y > 0.5;
                    let reached = (scroll_y + vh_f) / content_h;
                    changed |= self.app.reading.record_progress(
                        target,
                        reached,
                        Some(scroll_y),
                        moved,
                        reopen_threshold,
                    );
                }
            }
        }
        if changed {
            if let Err(error) = self.app.reading.save(&self.app.session_dir()) {
                tracing::warn!(%error,"Reading positions were not saved");
            }
        }
    }

    pub(super) fn reader_appearance_observations(&self) -> Vec<ReaderAppearanceObservation> {
        let plan = self.surface_plan();
        let layout_scale = self.app.shell_chrome_config().layout_scale(0);
        let mut raw = plan
            .iter()
            .filter_map(|surface| {
                let SurfaceKind::Content(node) = surface.kind else {
                    return None;
                };
                let reader = self
                    .content_sessions
                    .appearance(node, surface.id)?
                    .document()?
                    .session()
                    .as_any_ref()
                    .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()?;
                Some({
                    (
                        surface.id,
                        self.reader_appearance_role(node, surface.id, &plan),
                        surface.rect,
                        reader.viewport(),
                        reader.scroll_y(),
                        layout_scale,
                        tabard_preferences(reader.reading_preferences()),
                        reader.source_document(),
                    )
                })
            })
            .collect::<Vec<_>>();
        raw.sort_by_key(|(id, ..)| id.0);

        let mut sources = Vec::new();
        raw.into_iter()
            .map(
                |(
                    id,
                    role,
                    rect,
                    viewport,
                    scroll_y,
                    layout_scale,
                    reading_preferences,
                    source,
                )| {
                    let source_group = sources
                        .iter()
                        .position(|known| Arc::ptr_eq(known, &source))
                        .unwrap_or_else(|| {
                            sources.push(source);
                            sources.len() - 1
                        });
                    ReaderAppearanceObservation {
                        id,
                        role,
                        rect,
                        viewport,
                        scroll_y,
                        layout_scale,
                        reading_preferences,
                        source_group,
                    }
                },
            )
            .collect()
    }

    fn reader_appearance_role(
        &self,
        node: uuid::Uuid,
        id: SurfaceId,
        plan: &[crate::surface::Surface],
    ) -> ReaderAppearanceRole {
        for surface in plan {
            if let SurfaceKind::Graph(pane) = surface.kind
                && SurfaceId::content_appearance(node, 0x3000_0000_0000_0000 | pane.0) == id
            {
                return ReaderAppearanceRole::Inset;
            }
            if let SurfaceKind::Pane(pane) = surface.kind
                && matches!(
                    self.app.pane_content(pane),
                    Some(crate::panes::PaneContent::Workbench)
                )
                && let Some(target) = self.app.read_target_for_appearance(pane, node, id)
            {
                return if target.id() == node {
                    ReaderAppearanceRole::Workbench
                } else {
                    ReaderAppearanceRole::Duplicate
                };
            }
        }
        for (pane, content, _) in self.app.frisket.iter_leaves() {
            if matches!(content, crate::panes::PaneContent::Tile(member) if *member == node)
                && SurfaceId::content_appearance(node, 0x1000_0000_0000_0000 | pane.0) == id
            {
                return ReaderAppearanceRole::Tile;
            }
        }
        ReaderAppearanceRole::Unknown
    }

    pub(super) fn scroll_reader_appearance(
        &mut self,
        role: ReaderAppearanceRole,
        dy: f32,
    ) -> Result<(), String> {
        let appearances = self.reader_appearance_observations();
        let matching = appearances
            .iter()
            .filter(|appearance| appearance.role == role)
            .collect::<Vec<_>>();
        let [appearance] = matching.as_slice() else {
            return Err(format!(
                "scroll-reader {}: expected one live appearance, observed {}",
                role.label(),
                Self::describe_reader_appearances(&appearances)
            ));
        };
        self.deliver_wheel(
            appearance.rect.x + appearance.rect.w / 2.0,
            appearance.rect.y + appearance.rect.h / 2.0,
            0.0,
            dy,
        );
        Ok(())
    }

    pub(super) fn describe_reader_appearances(
        appearances: &[ReaderAppearanceObservation],
    ) -> String {
        appearances
            .iter()
            .map(|appearance| {
                format!(
                    "id={:#018x} role={} source={} rect={:.0},{:.0} {:.0}x{:.0} viewport={}x{} scroll={} layout_scale={} text_size={} column_em={}",
                    appearance.id.0,
                    appearance.role.label(),
                    appearance.source_group,
                    appearance.rect.x,
                    appearance.rect.y,
                    appearance.rect.w,
                    appearance.rect.h,
                    appearance.viewport.0,
                    appearance.viewport.1,
                    appearance.scroll_y,
                    appearance.layout_scale,
                    appearance.reading_preferences.text_size,
                    appearance.reading_preferences.column_em,
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}
