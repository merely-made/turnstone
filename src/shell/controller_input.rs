use inker::{
    SessionButtonState, SessionFocusDirection, SessionInput, SessionKey, SessionModifiers,
    SessionPointerButton,
};
use winit::event::MouseButton;
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};

use super::keys::KeyStroke;
use super::{NodeSessions, NodeSurfaces, Shell, content_link_target};
use crate::action::Action;
use crate::page_askers::ContentLink;

impl Shell {
    pub(super) fn controller_drives(&self, node: &uuid::Uuid) -> bool {
        let session = match self.app.focus {
            crate::surface::FocusTarget::Content {
                node: focused,
                appearance,
            } if focused == *node => self.content_sessions.surface_session(*node, appearance),
            _ => *node,
        };
        self.content_sessions.has_document(&session)
    }

    pub(super) fn session_modifiers(&self) -> SessionModifiers {
        SessionModifiers {
            shift: self.shift,
            control: self.ctrl,
            alt: self.alt,
            meta: self.meta,
        }
    }

    pub(super) fn document_input(&mut self, node: uuid::Uuid, input: SessionInput) -> Option<bool> {
        if !self.controller_drives(&node) {
            return None;
        }
        let appearance = match self.app.focus {
            crate::surface::FocusTarget::Content {
                node: focused,
                appearance,
            } if focused == node => appearance,
            _ => {
                self.surface_plan()
                    .into_iter()
                    .find(|surface| surface.kind == crate::surface::SurfaceKind::Content(node))?
                    .id
            },
        };
        self.content_input(appearance, pelt_core::PeltInput::Session(input))
    }

    pub(super) fn content_input(
        &mut self,
        appearance: crate::surface::SurfaceId,
        input: pelt_core::PeltInput,
    ) -> Option<bool> {
        self.sync_content_placements();
        let focused = matches!(
            &input,
            pelt_core::PeltInput::Keyboard(_)
                | pelt_core::PeltInput::ScrollKey(_)
                | pelt_core::PeltInput::Session(
                    SessionInput::Key { .. }
                        | SessionInput::KeyboardText(_)
                        | SessionInput::Text(_)
                        | SessionInput::Ime(_)
                        | SessionInput::FocusMove(_)
                )
        );
        let content = if focused {
            *self
                .content_sessions
                .pool
                .focused_content(self.input_window)?
        } else {
            self.content_sessions.pool.placement(&appearance)?.content
        };
        let mut input = input;
        if let Some(placement) = self.content_sessions.pool.placement(&appearance) {
            input.to_layout(placement.scale_factor);
        }
        let effect = if focused {
            super::window_input::focused_input(
                &mut self.content_sessions.pool,
                self.input_window,
                appearance,
                input,
            )
        } else {
            self.content_sessions.pool.input(&appearance, input)
        };
        let handled = self.apply_content_effect(content, effect);
        self.sync_ime_allowed();
        Some(handled)
    }

    pub(super) fn apply_content_effect(
        &mut self,
        content: super::content_pool::ContentKey,
        effect: pelt_core::PeltHostEffect,
    ) -> bool {
        let node = content.member();
        if let Some(error) = &effect.error {
            tracing::warn!(%node, %error, "content input failed");
        }
        let mut acted = false;
        if let Some(navigation) = effect.navigation {
            self.follow_content_link(content, navigation);
            acted = true;
        }
        if let Some(submission) = effect.submission {
            self.act(Action::BeginSmolwebSubmission {
                source: Some(node),
                target: submission.action,
            });
            acted = true;
        }
        if effect.handled || acted {
            self.refresh_knot_documents();
        }
        if effect.redraw || acted {
            self.request_redraw();
        }
        effect.handled || acted
    }

    fn follow_content_link(
        &mut self,
        content: super::content_pool::ContentKey,
        navigation: pelt_core::PeltNavigationRequest,
    ) {
        let node = content.member();
        let pelt_core::PeltNavigationRequest { request, cause } = navigation;
        let href = request.address.as_str();
        let asker = self.app.asker_in(node, Some(request.asker));
        if self.handle_saved_reader_quote_link(node, href) {
            return;
        }
        let url = content_link_target(&self.app, node, href);
        if super::practice_audio::blocks_content_navigation(&url) {
            tracing::debug!(%node, "content navigation cannot open a native recording practice pane");
            return;
        }
        if self.app.reading.sources.contains(&content.session())
            && matches!(&cause, pelt_core::PeltNavigationCause::Link { modifiers } if !modifiers.shift)
        {
            self.act(Action::FollowContentLink {
                source: node,
                url,
                new_surface: true,
                asker,
            });
            return;
        }
        let from_knot = self.content_sessions.session(&node).is_some_and(|session| {
            session
                .as_any_ref()
                .is::<crate::knot_authoring::KnotDocumentSession>()
        });
        let link = ContentLink {
            source: node,
            url,
            asker,
        };
        if let Some(action) = content_navigation(&mut self.app, link, from_knot, cause) {
            self.act(action);
        }
    }

    pub(super) fn document_key(
        &mut self,
        node: uuid::Uuid,
        stroke: KeyStroke<'_>,
    ) -> Option<bool> {
        let modifiers = self.session_modifiers();
        let Some(offer) = page_key(stroke, SessionButtonState::Pressed, modifiers) else {
            return self.controller_drives(&node).then_some(false);
        };
        offer_page_key(offer, |input| self.document_input(node, input))
    }

    fn release_document_key(&mut self, stroke: KeyStroke<'_>) {
        let crate::surface::FocusTarget::Content { node, .. } = self.app.focus else {
            return;
        };
        if super::frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            self.input_window,
            self.app.session_id.as_uuid(),
        ) {
            return;
        }
        let modifiers = self.session_modifiers();
        if let Some((key, _)) = page_key(stroke, SessionButtonState::Released, modifiers) {
            self.document_input(node, key);
        }
    }
}

pub(super) fn page_key(
    stroke: KeyStroke<'_>,
    state: SessionButtonState,
    modifiers: SessionModifiers,
) -> Option<(SessionInput, Option<SessionInput>)> {
    let key = session_key(stroke.key)?;
    let otherwise = match key {
        _ if state == SessionButtonState::Released => None,
        SessionKey::Tab if modifiers.shift => {
            Some(SessionInput::FocusMove(SessionFocusDirection::Backward))
        },
        SessionKey::Tab => Some(SessionInput::FocusMove(SessionFocusDirection::Forward)),
        _ => stroke
            .typed(modifiers)
            .map(|text| SessionInput::KeyboardText(text.to_owned())),
    };
    let key = SessionInput::Key {
        key,
        state,
        modifiers,
        repeat: stroke.repeat,
    };
    Some((key, otherwise))
}

pub(super) fn offer_page_key(
    (key, otherwise): (SessionInput, Option<SessionInput>),
    mut send: impl FnMut(SessionInput) -> Option<bool>,
) -> Option<bool> {
    let handled = send(key)?;
    match otherwise {
        Some(input) if !handled => send(input),
        _ => Some(handled),
    }
}

fn content_navigation(
    app: &mut crate::app::App,
    ContentLink { source, url, asker }: ContentLink,
    from_knot: bool,
    cause: pelt_core::PeltNavigationCause,
) -> Option<Action> {
    let exact_passage = from_knot
        && crate::saved_sources::parse_address(&url).is_ok_and(|target| {
            target.is_some_and(|target| {
                target.selector.is_some()
                    && crate::saved_sources::address(&target).as_deref() == Ok(url.as_str())
            })
        });
    if exact_passage {
        return Some(Action::OpenAddress(url));
    }
    let new_surface = matches!(&cause, pelt_core::PeltNavigationCause::Link { modifiers } if modifiers.control || modifiers.meta);
    if !new_surface
        && matches!(&cause, pelt_core::PeltNavigationCause::Link { modifiers } if modifiers.shift)
        && super::hosted::web_link(&url)
    {
        return Some(Action::KeepLink { source, url });
    }
    if !new_surface && app.peek_inline_reference(source, &url) {
        return None;
    }
    if crate::saved_sources::parse_address(&url).is_ok_and(|target| target.is_some()) {
        return Some(Action::OpenAddress(url));
    }
    match cause {
        pelt_core::PeltNavigationCause::Link { .. } => Some(Action::FollowContentLink {
            source,
            url,
            new_surface,
            asker,
        }),
        pelt_core::PeltNavigationCause::FormGet => Some(Action::OpenFormAnswer { url, asker }),
    }
}

#[cfg(test)]
#[path = "controller_input/navigation_tests.rs"]
mod navigation_tests;

pub(super) fn session_key(key: &WinitKey) -> Option<SessionKey> {
    Some(match key {
        WinitKey::Character(text) if text.as_str() == " " => SessionKey::Space,
        WinitKey::Character(text) => SessionKey::Character(text.to_string()),
        WinitKey::Named(named) => match named {
            WinitNamedKey::Enter => SessionKey::Enter,
            WinitNamedKey::Tab => SessionKey::Tab,
            WinitNamedKey::Backspace => SessionKey::Backspace,
            WinitNamedKey::Delete => SessionKey::Delete,
            WinitNamedKey::Escape => SessionKey::Escape,
            WinitNamedKey::ArrowLeft => SessionKey::ArrowLeft,
            WinitNamedKey::ArrowRight => SessionKey::ArrowRight,
            WinitNamedKey::ArrowUp => SessionKey::ArrowUp,
            WinitNamedKey::ArrowDown => SessionKey::ArrowDown,
            WinitNamedKey::Home => SessionKey::Home,
            WinitNamedKey::End => SessionKey::End,
            WinitNamedKey::PageUp => SessionKey::PageUp,
            WinitNamedKey::PageDown => SessionKey::PageDown,
            _ => return None,
        },
        _ => return None,
    })
}

pub(super) fn trace_native_ime(window: u64, ime: &winit::event::Ime) {
    let (kind, utf8_bytes, selection) = match ime {
        winit::event::Ime::Enabled => ("enabled", 0, None),
        winit::event::Ime::Disabled => ("disabled", 0, None),
        winit::event::Ime::Preedit(text, selection) => ("preedit", text.len(), *selection),
        winit::event::Ime::Commit(text) => ("commit", text.len(), None),
        _ => ("other", 0, None),
    };
    tracing::debug!(target: "turnstone::ime", window, kind, utf8_bytes, ?selection,
        "native IME event");
}

pub(super) fn session_ime(ime: &winit::event::Ime) -> Option<inker::SessionIme> {
    Some(match ime {
        winit::event::Ime::Enabled => inker::SessionIme::Enabled,
        winit::event::Ime::Preedit(text, selection) => inker::SessionIme::Preedit {
            text: text.clone(),
            selection: *selection,
        },
        winit::event::Ime::Commit(text) => inker::SessionIme::Commit(text.clone()),
        winit::event::Ime::Disabled => inker::SessionIme::Disabled,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winit_keys_map_to_the_neutral_vocabulary() {
        assert_eq!(
            session_key(&WinitKey::Character("a".into())),
            Some(SessionKey::Character("a".to_owned()))
        );
        assert_eq!(
            session_key(&WinitKey::Named(WinitNamedKey::Tab)),
            Some(SessionKey::Tab)
        );
        assert_eq!(
            session_key(&WinitKey::Named(WinitNamedKey::PageDown)),
            Some(SessionKey::PageDown)
        );
        assert_eq!(session_key(&WinitKey::Named(WinitNamedKey::F5)), None);
    }
}

impl Shell {
    pub(super) fn input_plan(&self, window: u64) -> Vec<crate::surface::Surface> {
        if window == 0 {
            self.surface_plan()
        } else {
            self.lens_windows
                .values()
                .find(|lens| lens.ordinal as u64 + 1 == window)
                .map(|lens| self.lens_plan(lens.ordinal, lens.width, lens.height))
                .unwrap_or_default()
        }
    }
    pub(super) fn focus_in_window(&self, window: u64, focus: crate::surface::FocusTarget) -> bool {
        use crate::surface::{FocusTarget, SurfaceKind};
        self.input_plan(window).iter().any(|surface| match focus {
            FocusTarget::Content { node, appearance } => {
                surface.id == appearance && surface.kind == SurfaceKind::Content(node)
            },
            FocusTarget::Pane(pane) => surface.kind == SurfaceKind::Pane(pane),
            FocusTarget::Graph(pane) => surface.kind == SurfaceKind::Graph(pane),
            _ => window == 0,
        })
    }
    pub(super) fn select_input_window(&mut self, window: u64) -> bool {
        let active = if window == 0 {
            self.primary_focused
        } else {
            self.lens_windows
                .values()
                .any(|lens| lens.ordinal as u64 + 1 == window && lens.focused)
        };
        if !active {
            return false;
        }
        if super::frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            window,
            self.app.session_id.as_uuid(),
        ) || self.focus_in_window(window, self.app.focus)
        {
            return true;
        }
        if let Some(focus) = self
            .window_focus
            .get(&window)
            .copied()
            .filter(|focus| self.focus_in_window(window, *focus))
        {
            self.app.focus = focus;
            return true;
        }
        if let Some(focus) = self.fallback_window_focus(window) {
            self.app.focus = focus;
            self.window_focus.insert(window, focus);
            return true;
        }
        false
    }
    pub(super) fn fallback_window_focus(&self, window: u64) -> Option<crate::surface::FocusTarget> {
        use crate::surface::{FocusTarget, SurfaceKind};
        let plan = self.input_plan(window);
        let focus = |surface: &crate::surface::Surface| match surface.kind {
            SurfaceKind::Pane(pane) => Some(FocusTarget::Pane(pane)),
            SurfaceKind::Graph(pane) => Some(FocusTarget::Graph(pane)),
            SurfaceKind::Content(node) => Some(FocusTarget::Content {
                node,
                appearance: surface.id,
            }),
            _ => None,
        };
        plan.iter().find(|surface| matches!(surface.kind, SurfaceKind::Pane(pane)|SurfaceKind::Graph(pane) if Some(pane)==self.app.active_pane))
            .and_then(focus).or_else(|| plan.iter().find_map(focus))
    }
    pub(super) fn native_input_focus(&mut self, window: u64, focused: bool) {
        if focused {
            self.select_input_window(window);
        } else {
            self.retire_frame_focus(window);
            if super::outer_workspace::retire_outer_capture(&mut self.outer_capture, window) {
                self.chrome.activity_cue(None);
            }
            if self.focus_in_window(window, self.app.focus) {
                self.window_focus.insert(window, self.app.focus);
            }
            self.touch_input
                .focus_lost(&mut self.content_sessions.pool, window);
            self.window_buttons.remove(&window);
            if self
                .contributed_pointer
                .is_some_and(|pointer| pointer.window == window)
            {
                let pointer = self.contributed_pointer.take().unwrap();
                if let crate::surface::SurfaceKind::Pane(pane) = pointer.surface.kind {
                    if let Some(surface) = self.renderers.contributed.get_mut(pane) {
                        surface.mouse_cancel(0., 0.);
                    }
                }
                self.pointer_capture = None;
            }
            if window == 0 {
                self.surface_pointer_buttons = inker::PointerButtons::NONE;
                self.pointer_capture = None;
            }
        }
        self.sync_content_placements();
        self.sync_ime_allowed();
    }
    pub(super) fn deliver_window_key(
        &mut self,
        window: u64,
        stroke: KeyStroke<'_>,
        pressed: bool,
    ) {
        let host_editor = self.app.omnibar.open
            || self.app.user_agent_decision.is_open()
            || self.app.document_find.open;
        if window != 0 && host_editor {
            return;
        }
        if !self.select_input_window(window) && !(window == 0 && host_editor) {
            return;
        }
        self.input_window = window;
        let held = self.chrome.focused(window as usize);
        let taken = self.deliver_surface_key(stroke.key, pressed, stroke.text);
        if !taken && !pressed && !host_editor {
            self.release_document_key(stroke);
        }
        if !taken && pressed {
            let size = if window == 0 {
                (self.width, self.height)
            } else {
                self.lens_windows
                    .values()
                    .find(|lens| lens.ordinal as u64 + 1 == window)
                    .map(|lens| (lens.width, lens.height))
                    .unwrap_or((1, 1))
            };
            self.on_key_in_window(window as usize, size, stroke);
            self.focus_from_keys |= self.chrome.focused(window as usize) != held;
        }
        if self.focus_in_window(window, self.app.focus) {
            self.window_focus.insert(window, self.app.focus);
        }
        self.input_window = 0;
        self.sync_ime_allowed();
    }
    pub(super) fn deliver_window_ime(&mut self, window: u64, ime: &winit::event::Ime) -> bool {
        if !self.select_input_window(window) {
            return false;
        }
        if window != 0
            && (self.app.omnibar.open
                || self.app.user_agent_decision.is_open()
                || self.app.document_find.open)
        {
            return false;
        }
        self.input_window = window;
        let handled = self.deliver_contributed_ime(ime) || self.deliver_document_ime(ime);
        tracing::debug!(target: "turnstone::ime", window, handled, "IME delivery");
        self.input_window = 0;
        handled
    }
    pub(super) fn content_wheel(
        &mut self,
        window: u64,
        appearance: crate::surface::SurfaceId,
        node: uuid::Uuid,
        local: (f32, f32),
        delta: (f32, f32),
    ) -> bool {
        if super::window_input::wheel_zoom(
            window,
            self.ctrl,
            delta.1,
            self.app.page_zoom_offered(node),
        ) {
            self.act(if delta.1 > 0. {
                Action::PageZoomIn { member: node }
            } else {
                Action::PageZoomOut { member: node }
            });
            return true;
        }
        self.content_input(
            appearance,
            pelt_core::PeltInput::Wheel {
                position: inker::PhysicalPosition {
                    x: local.0,
                    y: local.1,
                },
                delta,
                modifiers: self.session_modifiers(),
            },
        )
        .unwrap_or(false)
    }
}
