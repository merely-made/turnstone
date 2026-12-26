use super::*;

impl Shell {
    pub(in super::super) fn cambium_key(&self, key: &WinitKey) -> Option<cambium::KeyEvent> {
        cambium_winit::key_event_from_winit(
            key,
            cambium::Modifiers {
                shift: self.shift,
                ctrl: self.ctrl,
                alt: self.alt,
                meta: self.meta,
            },
        )
    }

    pub(in super::super) fn deliver_find_key(&mut self, event: cambium::KeyEvent) {
        let mut sizes = vec![(0, self.width as f32, self.height as f32)];
        sizes.extend(
            self.lens_windows
                .values()
                .map(|lens| (lens.ordinal + 1, lens.width as f32, lens.height as f32)),
        );
        self.chrome.sync(&self.app, &sizes);
        for reported in self.chrome.find_key(event) {
            if let Some(action) = crate::document_find::find_action(reported) {
                self.act(action);
            }
        }
        self.request_redraw();
    }

    pub(in super::super) fn type_surface_text(&mut self, text: &str) -> bool {
        if let crate::surface::FocusTarget::Pane(pane) = self.app.focus {
            if !self.inline_text_in_window(self.input_window) {
                return false;
            }
            for character in text.chars() {
                let key = WinitKey::Character(character.to_string().into());
                let Some(event) =
                    cambium_winit::key_event_from_winit(&key, cambium::Modifiers::default())
                else {
                    return false;
                };
                if !self.deliver_inline_event(pane, event) {
                    return false;
                }
            }
            return true;
        }
        let crate::surface::FocusTarget::Content { node, appearance } = self.app.focus else {
            return false;
        };
        let session = self.content_sessions.surface_session(node, appearance);
        if !self.content_sessions.has_surface(&session) {
            return text.chars().all(|character| {
                let key = WinitKey::Character(character.to_string().into());
                self.document_key(node, KeyStroke::new(&key)) == Some(true)
            });
        }
        for character in text.chars() {
            let text = character.to_string();
            let key = WinitKey::Character(text.clone().into());
            if !self.deliver_surface_key(&key, true, Some(&text)) {
                return false;
            }
            self.deliver_surface_key(&key, false, None);
        }
        true
    }

    pub(super) fn is_reopen_reading_chord(&self, key: &WinitKey) -> bool {
        let command = if cfg!(target_os = "macos") {
            self.meta && !self.ctrl
        } else {
            self.ctrl && !self.meta
        };
        command
            && self.shift
            && !self.alt
            && matches!(key, WinitKey::Character(s) if s.eq_ignore_ascii_case("t"))
    }

    pub(in super::super) fn deliver_surface_key(
        &mut self,
        key: &WinitKey,
        pressed: bool,
        text: Option<&str>,
    ) -> bool {
        if super::super::frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            self.input_window,
            self.app.session_id.as_uuid(),
        ) || (matches!(key, WinitKey::Named(WinitNamedKey::F6)) && !self.alt && !self.meta)
        {
            return false;
        }
        let crate::surface::FocusTarget::Content { node, appearance } = self.app.focus else {
            return false;
        };
        if self.app.omnibar.open
            || self.app.user_agent_decision.is_open()
            || self.app.document_find.open
            || self.is_reopen_reading_chord(key)
            || (self.ctrl && is_claimed_ctrl_chord(key))
            || self.browser_command(key).is_some()
            || (self.meta
                && matches!(key, WinitKey::Character(value) if value.eq_ignore_ascii_case("f")))
        {
            return false;
        }
        if matches!(key, WinitKey::Named(WinitNamedKey::Escape)) {
            return false;
        }
        let session = self.content_sessions.surface_session(node, appearance);
        if !self.content_sessions.has_surface(&session) {
            return false;
        }
        let key_code = windows_virtual_key(key);
        let event = inker::KeyboardEvent {
            key_code,
            scan_code: 0,
            modifiers: inker::KeyboardModifiers {
                shift: self.shift,
                ctrl: self.ctrl,
                alt: self.alt,
                meta: self.meta,
            },
            pressed,
            text: pressed.then(|| text.unwrap_or_default().to_string()),
        };
        self.content_input(appearance, pelt_core::PeltInput::Keyboard(event))
            .unwrap_or(false)
    }

    pub(in super::super) fn deliver_document_ime(&mut self, ime: &winit::event::Ime) -> bool {
        if super::super::frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            self.input_window,
            self.app.session_id.as_uuid(),
        ) {
            return true;
        }
        let crate::surface::FocusTarget::Content { node, appearance } = self.app.focus else {
            return false;
        };
        let Some(event) = super::super::controller_input::session_ime(ime) else {
            return false;
        };
        let session = self.content_sessions.surface_session(node, appearance);
        if self.content_sessions.has_surface(&session) {
            return self.content_sessions.deliver_hosted_ime(
                self.app.focus,
                self.input_window,
                event,
            );
        }
        self.document_input(node, inker::SessionInput::Ime(event))
            .unwrap_or(false)
    }

    pub(super) fn deliver_contributed_key(&mut self, key: &WinitKey) -> bool {
        let crate::surface::FocusTarget::Pane(pane_id) = self.app.focus else {
            return false;
        };
        if self.renderers.inline_mount(pane_id).is_some() {
            if matches!(key, WinitKey::Named(WinitNamedKey::Escape))
                && !self.app.sheet.is_some_and(|sheet| sheet.pane == pane_id)
            {
                self.renderers.blur_inline(pane_id);
                let plan = if self.input_window == 0 {
                    self.surface_plan()
                } else {
                    let Some(lens) = self
                        .lens_windows
                        .values()
                        .find(|lens| lens.ordinal as u64 + 1 == self.input_window)
                    else {
                        return false;
                    };
                    self.lens_plan(lens.ordinal, lens.width, lens.height)
                };
                self.app.focus = plan
                    .iter()
                    .find_map(|surface| match surface.kind {
                        crate::surface::SurfaceKind::Graph(pane) => {
                            Some(crate::surface::FocusTarget::Graph(pane))
                        },
                        _ => None,
                    })
                    .unwrap_or(crate::surface::FocusTarget::Pane(pane_id));
            } else {
                let modifiers = cambium::Modifiers {
                    shift: self.shift,
                    ctrl: self.ctrl,
                    alt: self.alt,
                    meta: self.meta,
                };
                let Some(event) = cambium_winit::key_event_from_winit(key, modifiers) else {
                    return false;
                };
                if !self.deliver_inline_event(pane_id, event) {
                    return false;
                }
            }
            self.sync_ime_allowed();
            self.request_redraw();
            return true;
        }
        if let Some(pane) = self.renderers.settings.get_mut(&pane_id) {
            if matches!(key, WinitKey::Named(WinitNamedKey::Escape)) {
                pane.blur();
                self.app.focus = crate::surface::FocusTarget::Graph(self.app.default_graph_pane());
                self.request_redraw();
                return true;
            }
            if matches!(key, WinitKey::Named(WinitNamedKey::Tab)) {
                pane.focus_traverse(!self.shift);
                return true;
            }
            let modifiers = cambium::Modifiers {
                shift: self.shift,
                ctrl: self.ctrl,
                alt: self.alt,
                meta: false,
            };
            return cambium_winit::key_event_from_winit(key, modifiers).is_some_and(|event| {
                pane.key(event);
                true
            });
        }
        if matches!(key, WinitKey::Named(WinitNamedKey::Escape)) {
            if let Some(pane) = self.renderers.contributed.get_mut(pane_id) {
                // Escape ends a drag first, and leaves the pane on the next press.
                if pane.cancel_leaf(sprigging::CancelReason::Escape).is_some() {
                    self.request_redraw();
                    return true;
                }
                pane.focus(None);
            }
            self.app.focus = crate::surface::FocusTarget::Graph(self.app.default_graph_pane());
            self.request_redraw();
            return true;
        }
        let Some(pane) = self.renderers.contributed.get_mut(pane_id) else {
            return false;
        };
        if matches!(key, WinitKey::Named(WinitNamedKey::Tab)) {
            pane.focus_traverse(!self.shift);
            self.request_redraw();
            return true;
        }
        let modifiers = cambium::Modifiers {
            shift: self.shift,
            ctrl: self.ctrl,
            alt: self.alt,
            meta: self.meta,
        };
        cambium_winit::key_event_from_winit(key, modifiers).is_some_and(|event| {
            pane.key(event);
            true
        })
    }

    pub(in super::super) fn deliver_contributed_ime(&mut self, ime: &winit::event::Ime) -> bool {
        if super::super::frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            self.input_window,
            self.app.session_id.as_uuid(),
        ) {
            return true;
        }
        let crate::surface::FocusTarget::Pane(pane_id) = self.app.focus else {
            return false;
        };
        if self.renderers.inline_mount(pane_id).is_some() {
            return self.renderers.inline_accepts_text(pane_id)
                && cambium_winit::ime_event_from_winit(ime)
                    .is_some_and(|event| self.deliver_inline_event(pane_id, event));
        }
        let Some(event) = cambium_winit::ime_event_from_winit(ime) else {
            return false;
        };
        if let Some(pane) = self.renderers.settings.get_mut(&pane_id) {
            pane.key(event);
            return true;
        }
        self.renderers
            .contributed
            .get_mut(pane_id)
            .is_some_and(|pane| {
                pane.key(event);
                true
            })
    }

    pub(in super::super) fn deliver_content_key(&mut self, stroke: KeyStroke<'_>) -> bool {
        let key = stroke.key;
        let crate::surface::FocusTarget::Content { node, appearance } = self.app.focus else {
            return false;
        };
        if self.document_key(node, stroke) == Some(true) {
            return true;
        }
        if matches!(key, WinitKey::Named(WinitNamedKey::Escape)) {
            self.app.focus = crate::surface::FocusTarget::Graph(self.app.default_graph_pane());
            self.request_redraw();
            return true;
        }
        let Some(scroll) = content_scroll_key(key, self.shift) else {
            return false;
        };
        let moved = self
            .content_input(appearance, pelt_core::PeltInput::ScrollKey(scroll))
            .unwrap_or(false);
        self.content_scroll_moved = Some(moved);
        if moved {
            self.request_redraw();
        }
        true
    }
}
