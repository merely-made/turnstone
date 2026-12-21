use super::{NodeSurfaces, Shell};
use crate::surface::{FocusTarget, SurfaceKind};

impl Shell {
    pub(super) fn activate_surface_accessibility(&mut self, node: uuid::Uuid, resync: bool) {
        let Some(producer) = self.content_sessions.surface_mut(&node) else {
            return;
        };
        let root = if resync {
            producer.request_accessibility_resync().map(Some)
        } else {
            producer.set_accessibility_active(true)
        };
        match root {
            Ok(Some(root)) => {
                if let Err(error) = self.surface_a11y.admit(node, root) {
                    tracing::warn!(%node, %error, "foreign accessibility admission refused");
                }
                self.sync_lens_semantics();
            },
            Ok(None) | Err(inker::SurfaceError::Unsupported(_)) => {},
            Err(error) => tracing::warn!(%node, %error, "foreign accessibility activation refused"),
        }
    }

    pub(super) fn resync_surface_accessibility(&mut self, node: uuid::Uuid) {
        self.retire_surface_semantics(node);
        self.push_a11y_tree();
        self.activate_surface_accessibility(node, true);
    }

    pub(super) fn drain_surface_accessibility(&mut self) {
        const MAX_UPDATES: usize = 256;
        let mut changed = false;
        for (node, producer) in self.content_sessions.surfaces_mut() {
            for _ in 0..MAX_UPDATES {
                let Some(update) = producer.poll_accessibility_update() else {
                    break;
                };
                changed = true;
                if let Err(error) = self.surface_a11y.apply(node, update) {
                    tracing::debug!(%node, %error, "foreign accessibility update refused");
                }
            }
        }
        if changed {
            self.sync_lens_semantics();
        }
    }

    pub(super) fn foreign_a11y_placements(&self) -> Vec<(uuid::Uuid, accesskit::Rect)> {
        self.window_foreign_a11y_placements(0)
    }

    pub(super) fn foreign_a11y_placements_in(
        &self,
        plan: &[crate::surface::Surface],
    ) -> Vec<(uuid::Uuid, accesskit::Rect)> {
        let mut plan = plan.to_vec();
        for surface in &mut plan {
            if let SurfaceKind::Content(member) = surface.kind {
                surface.kind =
                    SurfaceKind::Content(self.content_sessions.surface_session(member, surface.id));
            }
        }
        foreign_placements(&self.surface_a11y, self.hosted_focus(), &plan)
    }

    fn hosted_focus(&self) -> FocusTarget {
        match self.app.focus {
            FocusTarget::Content { node, appearance } => FocusTarget::Content {
                node: self.content_sessions.surface_session(node, appearance),
                appearance,
            },
            other => other,
        }
    }
    pub(super) fn window_foreign_a11y_placements(
        &self,
        slot: usize,
    ) -> Vec<(uuid::Uuid, accesskit::Rect)> {
        self.window_foreign_a11y_placements_with(slot, self.surface_plan())
    }

    pub(super) fn window_foreign_a11y_placements_with(
        &self,
        slot: usize,
        primary: Vec<crate::surface::Surface>,
    ) -> Vec<(uuid::Uuid, accesskit::Rect)> {
        let mut surfaces = vec![(0, primary)];
        let mut lenses = self.lens_windows.values().collect::<Vec<_>>();
        lenses.sort_by_key(|l| l.ordinal);
        surfaces.extend(
            lenses
                .into_iter()
                .map(|l| (l.ordinal + 1, self.lens_plan(l.ordinal, l.width, l.height))),
        );
        let appearances = surfaces.into_iter().flat_map(|(slot, plan)| {
            plan.into_iter().filter_map(move |surface| {
                let SurfaceKind::Content(node) = surface.kind else {
                    return None;
                };
                let node = self.content_sessions.surface_session(node, surface.id);
                self.surface_a11y
                    .ready(node)
                    .then_some(crate::window_projection::Appearance {
                        node,
                        slot,
                        appearance: surface.id.0,
                        rect: accesskit::Rect::new(
                            surface.rect.x as f64,
                            surface.rect.y as f64,
                            (surface.rect.x + surface.rect.w) as f64,
                            (surface.rect.y + surface.rect.h) as f64,
                        ),
                    })
            })
        });
        let focused = match self.hosted_focus() {
            FocusTarget::Content { node, appearance } => Some((node, appearance.0)),
            _ => None,
        };
        crate::window_projection::owners(appearances, focused)
            .into_values()
            .filter(|a| a.slot == slot)
            .map(|a| (a.node, a.rect))
            .collect()
    }
}

pub(super) fn foreign_placements(
    forest: &cambium_winit_a11y::guest::ForeignA11y,
    focus: FocusTarget,
    plan: &[crate::surface::Surface],
) -> Vec<(uuid::Uuid, accesskit::Rect)> {
    let mut placements = std::collections::BTreeMap::new();
    for surface in plan {
        let SurfaceKind::Content(node) = surface.kind else {
            continue;
        };
        if !forest.ready(node) {
            continue;
        }
        let rect = accesskit::Rect::new(
            surface.rect.x as f64,
            surface.rect.y as f64,
            (surface.rect.x + surface.rect.w) as f64,
            (surface.rect.y + surface.rect.h) as f64,
        );
        let focused = matches!(focus, FocusTarget::Content { node: current, appearance }
                if current == node && appearance == surface.id);
        if focused || !placements.contains_key(&node) {
            placements.insert(node, rect);
        }
    }
    placements.into_iter().collect()
}

pub(super) fn deliver_foreign_action(
    contents: &mut super::NodeDocuments,
    target: Result<uuid::Uuid, String>,
    placements: &[(uuid::Uuid, accesskit::Rect)],
    request: accesskit::ActionRequest,
) -> Result<(), String> {
    target.and_then(|node| {
        if !placements.iter().any(|(current, _)| *current == node) {
            return Err("foreign accessibility surface is no longer visible".to_owned());
        }
        contents
            .surface_mut(&node)
            .ok_or_else(|| "foreign accessibility producer retired".to_owned())
            .and_then(|producer| {
                producer
                    .send_accessibility_action(request)
                    .map_err(|error| error.to_string())
            })
    })
}
