use super::*;

impl Shell {
    /// Keys for the open connection answer. Escape closes a peek over it first.
    fn deliver_connection_key(&mut self, key: &WinitKey, peeking: bool) -> bool {
        use WinitNamedKey as Named;
        if self.ctrl || self.alt {
            return false;
        }
        match key {
            WinitKey::Named(Named::Escape) if peeking => return false,
            WinitKey::Named(Named::Escape) => {
                self.act(Action::ShowConnection(
                    crate::connection_answer::Command::Card(
                        graphshell_host::connection_answer::ConnectionCommand::Done,
                    ),
                ));
                return true;
            },
            WinitKey::Named(
                Named::Tab
                | Named::Enter
                | Named::ArrowUp
                | Named::ArrowDown
                | Named::ArrowLeft
                | Named::ArrowRight
                | Named::Home
                | Named::End,
            ) => {},
            WinitKey::Character(text) if text.as_str() == " " => {},
            _ => return false,
        }
        let Some(event) = self.cambium_key(key) else {
            return false;
        };
        for intent in self.chrome.connection_key(event) {
            super::super::input::dispatch_primary_chrome_press(self, Some(intent));
        }
        self.request_redraw();
        true
    }

    pub(in super::super) fn on_key_in_window(
        &mut self,
        slot: usize,
        size: (u32, u32),
        stroke: KeyStroke<'_>,
    ) {
        let key = stroke.key;
        let in_area = slot == 0 && self.chrome.area().is_some();
        if slot == 0
            && matches!(key, WinitKey::Named(WinitNamedKey::Escape))
            && (self.chrome.cancel_history() || self.cancel_activity_drag()
                || self.renderers.settings.values_mut().any(|p|p.cancel_result_drag()))
        {
            self.request_redraw();
            return;
        }
        if !in_area
            && (matches!(key, WinitKey::Named(WinitNamedKey::ContextMenu))
                || self.shift && matches!(key, WinitKey::Named(WinitNamedKey::F10)))
            && let crate::surface::FocusTarget::Pane(pane) = self.app.focus
            && let Some(cmd) = self
                .renderers
                .settings
                .get(&pane)
                .and_then(|p| p.member_secondary())
        {
            self.invoke_named(cmd);
            return;
        }
        if in_area
            && (matches!(key, WinitKey::Named(WinitNamedKey::ContextMenu))
                || self.shift && matches!(key, WinitKey::Named(WinitNamedKey::F10)))
            && let Some(intent) = self.chrome.focused_member_context()
        {
            match intent {
                crate::chrome_view::ChromeIntent::Named(id) => self.invoke_named(id),
                crate::chrome_view::ChromeIntent::Customize(id) => {
                    self.act(Action::CustomizeControls(id))
                },
                _ => {},
            }
            return;
        }
        if in_area
            && (matches!(key, WinitKey::Named(WinitNamedKey::ContextMenu))
                || self.shift && matches!(key, WinitKey::Named(WinitNamedKey::F10)))
            && (self.chrome.held_history_menu() || self.chrome.held_activity_menu())
        {
            self.request_redraw();
            return;
        }
        let peek_keys = slot == 0
            && !in_area
            && !self.app.omnibar.open
            && !self.app.user_agent_decision.is_open()
            && self.chrome.focus_cards_visible()
            && self
                .app
                .reading
                .cards
                .peek
                .as_ref()
                .is_some_and(|t| self.app.valid_focus_card(t));
        if slot == 0
            && !in_area
            && self.chrome.connection_has_keys()
            && self.deliver_connection_key(key, peek_keys)
        {
            return;
        }
        if peek_keys && matches!(key, WinitKey::Named(WinitNamedKey::Escape)) {
            self.act(Action::FocusCard(crate::focus_card::Command::DismissPeek));
            return;
        }
        if peek_keys
            && matches!(
                key,
                WinitKey::Named(WinitNamedKey::Tab | WinitNamedKey::Enter)
            )
            || (peek_keys && matches!(key, WinitKey::Character(text) if text.as_str() == " "))
        {
            if let Some(event) = self.cambium_key(key) {
                let intents = self.chrome.focus_card_key(event);
                for intent in intents {
                    super::super::input::dispatch_primary_chrome_press(self, Some(intent));
                }
                self.request_redraw();
                return;
            }
        }
        if slot == 0 {
            let menu_key = match key {
                WinitKey::Named(WinitNamedKey::Escape) => Some("escape"),
                WinitKey::Named(WinitNamedKey::Enter) => Some("enter"),
                WinitKey::Named(WinitNamedKey::ArrowUp) => Some("up"),
                WinitKey::Named(WinitNamedKey::ArrowDown) => Some("down"),
                WinitKey::Named(WinitNamedKey::ArrowLeft) => Some("left"),
                WinitKey::Named(WinitNamedKey::ArrowRight) => Some("right"),
                WinitKey::Named(WinitNamedKey::Home) => Some("home"),
                WinitKey::Named(WinitNamedKey::End) => Some("end"),
                WinitKey::Character(text) if text.as_str() == " " => Some("enter"),
                _ => None,
            };
            if let Some(intents) = menu_key.and_then(|key| self.chrome.menu_key(key)) {
                self.deliver_chrome_keys(intents);
                self.request_redraw();
                return;
            }
        }
        if self.app.user_agent_decision.is_open() && self.deliver_clipboard_key(key) {
            return;
        }
        if let Some(decision) = self.app.user_agent_decision.active() {
            let request = decision.request();
            let action = match decision {
                crate::user_agent_decision::PendingUserAgentDecision::Permission { .. } => {
                    matches!(key, WinitKey::Named(WinitNamedKey::Escape)).then_some(
                        Action::ChoosePermission {
                            request,
                            choice: crate::user_agent_decision::PermissionChoice::Dismiss,
                        },
                    )
                },
                crate::user_agent_decision::PendingUserAgentDecision::Authentication { .. } => {
                    match key {
                        WinitKey::Named(WinitNamedKey::Escape) => {
                            Some(Action::CancelAuthentication { request })
                        },
                        WinitKey::Named(WinitNamedKey::Enter) => {
                            Some(Action::SubmitAuthentication { request })
                        },
                        WinitKey::Named(WinitNamedKey::Tab) => {
                            Some(Action::FocusAuthenticationField(
                                match self.app.user_agent_decision.authentication.field {
                                    crate::user_agent_decision::AuthenticationField::Username => {
                                        crate::user_agent_decision::AuthenticationField::Password
                                    },
                                    crate::user_agent_decision::AuthenticationField::Password => {
                                        crate::user_agent_decision::AuthenticationField::Username
                                    },
                                },
                            ))
                        },
                        WinitKey::Named(WinitNamedKey::Backspace) => {
                            Some(Action::BackspaceAuthentication)
                        },
                        _ => stroke
                            .typed(self.session_modifiers())
                            .map(|text| Action::InsertAuthentication(text.to_owned())),
                    }
                },
            };
            if let Some(action) = action {
                self.act(action);
            }
            return;
        }
        if !self.app.omnibar.open
            && !self.app.document_find.open
            && self.is_reopen_reading_chord(key)
        {
            self.act(Action::ReopenClosedReading);
            return;
        }
        if !self.app.omnibar.open
            && !self.app.document_find.open
            && matches!(key, WinitKey::Named(WinitNamedKey::Escape))
            && let Some(target) = self
                .app
                .focused_read_target()
                .filter(|target| self.app.reading.find.get(target).is_some_and(|ui| ui.open))
        {
            self.act(Action::Reading(crate::reading_view::ReadAction::Command(
                target,
                cambium::ReadCommand::CloseFind,
            )));
            return;
        }
        if matches!(key, WinitKey::Named(WinitNamedKey::Escape))
            && !self.app.omnibar.open
            && !self.app.document_find.open
            && let Some(target) = self.app.focused_read_target().filter(|target| {
                self.app
                    .reading
                    .find
                    .get(target)
                    .is_some_and(|ui| ui.appearance_open)
            })
        {
            self.act(Action::Reading(crate::reading_view::ReadAction::Command(
                target,
                cambium::ReadCommand::Appearance,
            )));
            return;
        }
        if self
            .cambium_key(key)
            .as_ref()
            .is_some_and(cambium::is_find_shortcut)
        {
            if let Some(target) = self.app.focused_read_target() {
                self.act(Action::Reading(crate::reading_view::ReadAction::Command(
                    target,
                    cambium::ReadCommand::Find,
                )));
            } else {
                self.act(Action::OpenDocumentFind);
            }
            return;
        }
        if self.deliver_frame_key(slot, size, key) {
            return;
        }
        if slot == 0 && self.app.history_page.open && !self.app.document_find.open {
            if let Some(chord) = self.browser_command(key) {
                match chord {
                    crate::shell_services::BrowserCommand::NewTile => {
                        self.act(Action::NewTile);
                        return;
                    },
                    crate::shell_services::BrowserCommand::Address => {
                        self.app.history_page.focused_control = None;
                        self.act(Action::OmnibarOpen { command: false });
                        return;
                    },
                    _ => {},
                }
            }
            match key {
                WinitKey::Named(WinitNamedKey::Escape) => {
                    self.act(Action::OmnibarClose);
                    return;
                },
                WinitKey::Named(WinitNamedKey::Tab) if !self.ctrl && !self.alt && !self.meta => {
                    let step = if self.shift { -1 } else { 1 };
                    self.act(Action::HistoryPage(
                        crate::history_page::HistoryPageAction::StepFocus(step),
                    ));
                    return;
                },
                WinitKey::Named(WinitNamedKey::Enter)
                    if self.app.history_page.focused_control.is_some() =>
                {
                    self.act(Action::HistoryPage(
                        crate::history_page::HistoryPageAction::ActivateFocused,
                    ));
                    return;
                },
                WinitKey::Character(s)
                    if s.as_str() == " "
                        && !self.ctrl
                        && !self.alt
                        && !self.meta
                        && self.app.history_page.focused_control.is_some() =>
                {
                    self.act(Action::HistoryPage(
                        crate::history_page::HistoryPageAction::ActivateFocused,
                    ));
                    return;
                },
                WinitKey::Named(WinitNamedKey::ArrowDown)
                    if !self.ctrl
                        && !self.alt
                        && !self.meta
                        && self.app.history_page.focused_control.is_some() =>
                {
                    self.act(Action::HistoryPage(
                        crate::history_page::HistoryPageAction::StepFocus(1),
                    ));
                    return;
                },
                WinitKey::Named(WinitNamedKey::ArrowUp)
                    if !self.ctrl
                        && !self.alt
                        && !self.meta
                        && self.app.history_page.focused_control.is_some() =>
                {
                    self.act(Action::HistoryPage(
                        crate::history_page::HistoryPageAction::StepFocus(-1),
                    ));
                    return;
                },
                _ => {
                    if self.app.omnibar.open
                        && self.app.history_page.focused_control.is_some()
                        && stroke.text_command(self.session_modifiers()).is_some()
                    {
                        self.app.history_page.focused_control = None;
                    }
                },
            }
        }
        if !self.app.omnibar.open
            && !self.app.document_find.open
            && let Some(chord) = self.browser_command(key)
        {
            if let Some(action) = self.chord_action(chord) {
                let _ = self.act_command(action);
            }
            return;
        }
        if !self.app.omnibar.open && !self.app.document_find.open
            && let Some(key)=browser_chord::key_chord(key,self.ctrl,self.alt,self.shift)
            && let Some(id)=self.app.personal.shortcut(key) {
            if !stroke.repeat { self.invoke_named(id); }
            return;
        }
        if self.ctrl
            && let WinitKey::Character(value) = key
            && let Some(chord) = PageZoomChord::for_character(value)
        {
            if let Some((member, _)) = self.app.browser_command_target() {
                self.act(chord.action(member));
            }
            return;
        }
        if self.deliver_clipboard_key(key) {
            return;
        }
        if self.app.document_find.open {
            if let Some(event) = self.cambium_key(key) {
                self.deliver_find_key(event);
            }
            return;
        }
        if !self.app.omnibar.open
            && !self.ctrl
            && !self.alt
            && !self.meta
            && let crate::surface::FocusTarget::Graph(pane) = self.app.focus
            && self.map_document_key(pane, key)
        {
            self.request_redraw();
            return;
        }
        if !self.app.omnibar.open && self.deliver_contributed_key(key) {
            self.request_redraw();
            return;
        }
        if !self.app.omnibar.open && self.deliver_content_key(stroke) {
            return;
        }
        if !self.app.omnibar.open
            && !self.ctrl
            && !self.alt
            && !self.meta
            && !self.shift
            && matches!(key, WinitKey::Named(WinitNamedKey::Enter))
            && let crate::surface::FocusTarget::Graph(pane) = self.app.focus
            && let Some(member) = self.app.graph_pane_focused_member(pane)
            && let Some(graph) = self.app.graph_for_pane(pane)
        {
            let effects = self.app.read_member_in_graph(graph, member);
            self.run_effects(effects);
            return;
        }
        let action = if self.app.omnibar.open {
            match key {
                WinitKey::Named(WinitNamedKey::Escape) => Some(Action::OmnibarClose),
                WinitKey::Named(WinitNamedKey::Enter) => Some(Action::OmnibarCommit),
                WinitKey::Named(WinitNamedKey::ArrowUp) => Some(Action::OmnibarMove(-1)),
                WinitKey::Named(WinitNamedKey::ArrowDown) => Some(Action::OmnibarMove(1)),
                WinitKey::Character(s) if self.ctrl && s.eq_ignore_ascii_case("d") => {
                    Some(Action::OmnibarToggleKeepSelected)
                },
                _ => stroke
                    .text_command(self.session_modifiers())
                    .map(Action::OmnibarEdit),
            }
        } else if matches!(self.app.focus, crate::surface::FocusTarget::Pane(_)) {
            None
        } else if matches!(self.app.focus, crate::surface::FocusTarget::Content { .. }) {
            let editing = super::super::window_input::document_accepts_ime(
                &self.content_sessions.pool,
                self.app.focus,
                self.input_window,
            );
            (!editing && matches!(key, WinitKey::Named(WinitNamedKey::Delete)))
                .then_some(Action::DeleteFocusedNode)
        } else {
            canvas_shortcut_action(key, self.ctrl)
        };
        if let Some(action) = action {
            if self.app.omnibar.open {
                self.act(action);
            } else {
                let _ = self.act_command(action);
            }
        }
    }
}
