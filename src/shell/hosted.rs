// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Window state belongs to a producer admission, never just the node UUID.
use super::content_pool::{ContentKey, NodeDocuments};
use crate::surface::{FocusTarget, Rect, SurfaceId};
use inker::{SurfaceError, SurfaceImeEvent};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct HostState {
    pub(super) downloads: std::collections::HashMap<u64, super::hosted_download::Transfer>,
    visible: Option<bool>,
    windows: Vec<u64>,
    direct: bool,
    viewport: Option<SurfaceId>,
    cue: Option<(inker::webcue::FrameStamp, super::CompositeLayer)>,
    scale: Option<f32>,
    focus: Option<(SurfaceId, u64)>,
    accepts_ime: bool,
    composing: bool,
    pub(super) ime_changed: bool,
    #[cfg(all(feature = "weld", any(windows, target_os = "macos")))]
    pub(super) popup: Option<super::weld::popup::Popup>,
}

impl HostState {
    pub(super) fn navigation_started(&mut self) {
        // The editor belongs to the retiring document. Do not send the new
        // document a cancel for an input it never received.
        self.composing = false;
        #[cfg(all(feature = "weld", any(windows, target_os = "macos")))]
        {
            self.popup = None;
        }
    }

    pub(super) fn retained_cue(
        &self,
        surface: &crate::surface::Surface,
    ) -> Option<super::CompositeLayer> {
        let (_, source) = self.cue.as_ref()?;
        let mut layer = source.clone();
        layer.id = surface.id.0;
        layer.kind = surface.kind;
        layer.placement =
            netrender::external_texture::ExternalTexturePlacement::new(surface.rect.dest())
                .with_alpha(layer.alpha.clone().ok()?);
        Some(layer)
    }
}

impl NodeDocuments {
    /// Use the union of the primary and lens plans. A shared page has one
    /// viewport: its focused appearance takes precedence, then plan order.
    pub(super) fn sync_hosted(
        &mut self,
        plan: &[(SurfaceId, pelt_core::PeltPlacement<ContentKey>)],
    ) {
        for (key, content) in self.pool.surfaces_mut() {
            let ContentKey::Node(node) = *key else {
                continue;
            };
            let state = self.hosted.entry(node).or_default();
            // Pelt otherwise marks every surface pending on every document
            // turn, including turns in a different window. The direct mailbox
            // clock below polls producers independently of scene construction.
            if !state.direct && content.cue_surface().is_none() {
                state.direct = true;
                content.set_surface_frame_signal(std::sync::Arc::new(
                    std::sync::atomic::AtomicBool::new(false),
                ));
            }
            state.windows.clear();
            state.windows.extend(
                plan.iter()
                    .filter(|(_, p)| {
                        p.content == *key && p.visible && p.rect.width > 0. && p.rect.height > 0.
                    })
                    .map(|(_, p)| p.window),
            );
            let Some(producer) = content.surface_producer_mut() else {
                continue;
            };
            let placement = plan
                .iter()
                .filter(|(_, p)| {
                    p.content == *key && p.visible && p.rect.width > 0. && p.rect.height > 0.
                })
                .min_by_key(|(_, p)| !p.focused);
            state.viewport = placement.map(|(id, _)| *id);
            let focus = placement
                .filter(|(_, p)| p.focused)
                .map(|(id, p)| (*id, p.window));
            let accepts = producer.accepts_ime();
            if state.focus != focus || state.accepts_ime != accepts {
                if std::mem::take(&mut state.composing) {
                    let _ = producer.send_ime_input(SurfaceImeEvent::Cancel);
                }
                state.ime_changed = true;
                state.focus = focus;
                state.accepts_ime = accepts;
            }
            if let Some((_, p)) = placement
                && state.scale != Some(p.scale_factor)
            {
                match producer.set_scale_factor(p.scale_factor) {
                    Ok(()) | Err(SurfaceError::Unsupported(_)) => {
                        state.scale = Some(p.scale_factor)
                    },
                    Err(error) => tracing::warn!(%node, %error, "browser display scale refused"),
                }
            }
            let visible = placement.is_some();
            if state.visible != Some(visible) {
                match producer.set_visible(visible) {
                    Ok(()) | Err(SurfaceError::Unsupported(_)) => state.visible = Some(visible),
                    Err(error) => tracing::warn!(%node, %error, "browser visibility refused"),
                }
                #[cfg(all(feature = "weld", any(windows, target_os = "macos")))]
                if !visible {
                    state.popup = None;
                }
            }
        }
    }

    /// One viewport and one destructive mailbox read per direct producer.
    /// The placement chosen for scale owns geometry too. A repaint, especially
    /// one in another window, must not resize the page or steal a frame.
    pub(super) fn acquire_direct(
        &mut self,
        node: Uuid,
    ) -> Result<Option<inker::SurfaceFrame>, String> {
        let Some(owner) = self
            .hosted
            .get(&node)
            .filter(|state| state.direct)
            .and_then(|state| state.viewport)
        else {
            return Ok(None);
        };
        if !self
            .pool
            .placement(&owner)
            .is_some_and(|p| p.content == ContentKey::Node(node))
        {
            return Ok(None);
        }
        match self.pool.try_frame(&owner)? {
            Some(pelt_core::PeltLayer::Surface(result)) => result,
            _ => Ok(None),
        }
    }

    pub(super) fn paint_frame(
        &mut self,
        node: Uuid,
        appearance: &SurfaceId,
    ) -> Option<pelt_core::PeltLayer<netrender::Scene>> {
        if self.hosted.get(&node).is_some_and(|s| s.direct) {
            let p = self.pool.placement(appearance)?;
            return (p.content == ContentKey::Node(node)
                && p.visible
                && self
                    .pool
                    .admits(appearance, self.pool.placement_generation(appearance)?))
            .then_some(pelt_core::PeltLayer::Surface(Ok(None)));
        }
        super::render::lens_content_frame(&mut self.pool, appearance)
    }

    pub(super) fn hosted_ime_target(&self, focus: FocusTarget, window: u64) -> Option<Uuid> {
        let FocusTarget::Content { node, appearance } = focus else {
            return None;
        };
        let state = self.hosted.get(&node)?;
        let placement = self.pool.placement(&appearance)?;
        (state.accepts_ime
            && state.focus == Some((appearance, window))
            && placement.content == ContentKey::Node(node)
            && placement.window == window
            && placement.focused
            && self.pool.focused_content(window) == Some(&placement.content)
            && self
                .pool
                .admits(&appearance, self.pool.placement_generation(&appearance)?))
        .then_some(node)
    }

    pub(super) fn deliver_hosted_ime(
        &mut self,
        focus: FocusTarget,
        window: u64,
        ime: inker::SessionIme,
    ) -> bool {
        let Some(node) = self.hosted_ime_target(focus, window) else {
            return false;
        };
        let event = match SurfaceImeEvent::from_session(ime) {
            Ok(Some(event)) => event,
            Ok(None) => return true,
            Err(error) => {
                tracing::warn!(%node, %error, "invalid IME selection");
                return false;
            },
        };
        let state = self.hosted.get_mut(&node).unwrap();
        let composing = matches!(event, SurfaceImeEvent::Preedit { .. });
        if matches!(event, SurfaceImeEvent::Cancel) && !state.composing {
            return true;
        }
        let Some(producer) = self
            .pool
            .content_mut(&ContentKey::Node(node))
            .and_then(|content| content.surface_producer_mut())
        else {
            return false;
        };
        match producer.send_ime_input(event) {
            Ok(()) => {
                state.composing = composing;
                true
            },
            Err(SurfaceError::Unsupported(_)) => false,
            Err(error) => {
                tracing::warn!(%node, %error, "hosted text input refused");
                false
            },
        }
    }

    pub(super) fn hosted_cursor(&mut self, focus: FocusTarget, window: u64) -> Option<Rect> {
        let node = self.hosted_ime_target(focus, window)?;
        let FocusTarget::Content { appearance, .. } = focus else {
            return None;
        };
        let p = self.pool.placement(&appearance)?;
        let origin = (p.rect.x * p.scale_factor, p.rect.y * p.scale_factor);
        let bounds = self
            .get_mut(&node)?
            .surface_producer_mut()?
            .poll_ime_composition()?
            .bounds;
        // Only the placement origin is logical. CEF reports physical bounds.
        Some(Rect::new(
            origin.0 + bounds.x as f32,
            origin.1 + bounds.y as f32,
            bounds.width.max(1) as f32,
            bounds.height.max(1) as f32,
        ))
    }
}

/// A URL-only notification has no right to navigate a privileged address
/// (including private saved sources or local files).
pub(super) fn web_link(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http") && u.username().is_empty() && u.password().is_none()
    })
}

impl super::Shell {
    pub(super) fn offer_hosted_link(
        &mut self,
        node: Uuid,
        point: Option<(f64, f64)>,
        url: Option<String>,
    ) {
        // Never steal a host editor, or trust the current keyboard modifiers
        // as evidence of a gesture on an earlier asynchronous navigation.
        if self.app.omnibar.open
            || self.app.document_find.open
            || self.app.user_agent_decision.is_open()
        {
            return;
        }
        let FocusTarget::Content {
            node: owner,
            appearance,
        } = self.app.focus
        else {
            return;
        };
        let Some(p) = self.content_sessions.pool.placement(&appearance) else {
            return;
        };
        if node != owner
            || p.content != ContentKey::Node(node)
            || !p.visible
            || !p.focused
            || self.content_sessions.pool.focused_content(p.window) != Some(&p.content)
        {
            return;
        }
        let link = url.filter(|url| web_link(url)).map(|url| (node, url));
        if point.is_none() && link.is_none() {
            return;
        }
        let at = if p.window == 0 {
            let (x, y) = point.unwrap_or_default();
            let scale = p.scale_factor;
            (
                (p.rect.x * scale + x as f32).clamp(0., self.width as f32),
                (p.rect.y * scale + y as f32).clamp(0., self.height as f32),
            )
        } else {
            // The command palette lives on the primary window.
            (self.width as f32 * 0.5, self.height as f32 * 0.5)
        };
        self.act(crate::action::Action::OmnibarOpenAt { at, link });
    }
}

impl super::Shell {
    /// A poll is not a repaint. Import immediately while synchronization
    /// belongs to this producer; only changed windows need native work.
    pub(super) fn poll_hosted_frames(&mut self) -> std::collections::HashSet<u64> {
        let mut dirty = std::collections::HashSet::new();
        #[cfg(any(
            all(feature = "weld", target_os = "macos"),
            all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
        ))]
        {
            let Some(host) = self.host.as_ref() else {
                return dirty;
            };
            let device = host.device().clone();
            let queue = host.queue().clone();
            let mut failures = Vec::new();
            let nodes: Vec<_> = self
                .content_sessions
                .hosted
                .iter()
                .filter(|(_, s)| s.direct && !s.windows.is_empty())
                .map(|(node, _)| *node)
                .collect();
            for node in nodes {
                let mut changed = false;
                match self.content_sessions.acquire_direct(node) {
                    Ok(Some(frame)) => {
                        let cached = self.surface_frames.entry(node).or_default();
                        if let Err(error) = super::surface_frames::update_imported_frame(
                            cached,
                            frame,
                            &device,
                            &queue,
                            #[cfg(all(feature = "scry", windows))]
                            self.scry_frame_importers.get(&node),
                        ) {
                            failures.push((node, error.to_string()));
                            continue;
                        }
                        changed = true;
                    },
                    Ok(None) => {},
                    Err(error) => {
                        failures.push((node, error.to_string()));
                        continue;
                    },
                }
                #[cfg(feature = "weld")]
                match self.content_sessions.poll_popup(node, &device, &queue) {
                    Ok(widget) => changed |= widget,
                    Err(error) => {
                        tracing::warn!(%node, %error, "widget import refused");
                        if let Some(state) = self.content_sessions.hosted.get_mut(&node) {
                            changed |= state.popup.take().is_some();
                        }
                    },
                }
                if let Some(state) = self.content_sessions.hosted.get(&node)
                    && (changed || state.composing)
                {
                    dirty.extend(state.windows.iter().copied());
                }
            }
            self.fail_surface_frames(failures);
        }
        // Shared native browsers retain a ticketed texture, not a direct
        // surface frame. A retained stamp alone is not a reason to redraw.
        let shared: Vec<_> = self
            .content_sessions
            .hosted
            .iter()
            .filter_map(|(node, state)| (!state.direct).then_some((*node, state.viewport?)))
            .collect();
        for (node, owner) in shared {
            let Some(placement) = self.content_sessions.pool.placement(&owner) else {
                continue;
            };
            if placement.content != ContentKey::Node(node) {
                continue;
            }
            let scale = placement.scale_factor;
            let r = placement.rect;
            let surface = crate::surface::Surface {
                id: owner,
                kind: crate::surface::SurfaceKind::Content(node),
                rect: Rect::new(r.x * scale, r.y * scale, r.width * scale, r.height * scale),
            };
            match self.poll_cue_browser(&surface, scale) {
                Ok(Some((stamp, layer))) => {
                    let Some(state) = self.content_sessions.hosted.get_mut(&node) else {
                        continue;
                    };
                    if state.cue.as_ref().is_none_or(|(old, cached)| {
                        *old != stamp || cached.dimensions != layer.dimensions
                    }) || state.composing
                    {
                        dirty.extend(state.windows.iter().copied());
                    }
                    state.cue = Some((stamp, layer));
                },
                Ok(None) => {},
                Err(error) => {
                    tracing::warn!(%node, %error, "shared browser import failed");
                    self.retire_failed_page(node, &error);
                },
            }
        }
        dirty
    }
}

use super::NodeSessions;
impl super::Shell {
    pub(super) fn has_live_content(&self, node: &uuid::Uuid) -> bool {
        self.content_sessions.contains_key(node)
    }

    pub(super) fn has_independent_reader_appearance(&self, node: &uuid::Uuid) -> bool {
        self.content_sessions.session(node).is_some_and(|session| {
            session
                .as_any_ref()
                .is::<mere_document_lanes::ReaderDocumentSession>()
        })
    }

    pub(super) fn clear_surface_content(&mut self) {
        self.retire_all_page_drags();
        self.cancel_content_pointer();
        self.cue_frames.clear();
        self.content_sessions.retain_appearances(|_, _| false);
        self.clear_surface_semantics();
        self.content_sessions
            .retain(|_, content| content.lane() != pelt_core::PeltLane::Surface);
        self.surface_find_requests.clear();
        self.page_captures.clear_surfaces();
        #[cfg(any(
            all(feature = "weld", target_os = "macos"),
            all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
        ))]
        self.surface_frames.clear();
        #[cfg(all(feature = "scry", windows))]
        self.scry_frame_importers.clear();
    }

    pub(super) fn clear_reader_appearances(&mut self, node: uuid::Uuid) {
        self.content_sessions.clear_appearances(node);
    }
}
