use cambium::{ClipboardCommand, TextCommand, TextInput};
use genet_clipboard::{ClipboardError, TextClipboard};
use inker::{SessionButtonState, SessionInput, SessionKey};
use winit::keyboard::Key as WinitKey;

use super::Shell;
use super::keys::KeyStroke;
use super::window_input::Pool;
use crate::action::Action;
use crate::surface::{FocusTarget, SurfaceId};

#[cfg(test)]
#[path = "clipboard/tests.rs"]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PageEdit {
    Copy(String),
    Cut(String),
    Paste { lines: bool },
}

pub(super) fn open_clipboard() -> Result<Box<dyn TextClipboard>, String> {
    if std::env::var_os("TURNSTONE_SCENARIO").is_some() {
        return Ok(Box::new(genet_clipboard::MemoryClipboard::new()));
    }
    match genet_clipboard::SystemClipboard::new() {
        Ok(clipboard) => Ok(Box::new(clipboard)),
        Err(error) => {
            tracing::warn!(%error, "the system clipboard is unavailable");
            Err(error.to_string())
        },
    }
}

impl Shell {
    pub(super) fn deliver_clipboard_key(&mut self, key: &WinitKey) -> bool {
        let Some(command) = self
            .cambium_key(key)
            .as_ref()
            .and_then(cambium::clipboard_command_from_key)
        else {
            return false;
        };
        if self.app.user_agent_decision.is_open() {
            if command == ClipboardCommand::Paste
                && self.app.user_agent_decision.accepts_text()
                && let Some(text) = self.paste_text(false)
            {
                self.act(Action::InsertAuthentication(text));
            }
            return true;
        }
        if self.app.omnibar.open {
            let input = self.app.omnibar.input.clone();
            let secret = self.app.omnibar.sensitive();
            let lines = self.app.omnibar.holds_lines();
            if let Some(edit) = self.field_edit(command, &input, secret, lines) {
                self.act(Action::OmnibarEdit(edit));
            }
            return true;
        }
        if self.app.document_find.open {
            let mut input = self.app.document_find.input.clone();
            if let Some(edit) = self.field_edit(command, &input, false, false)
                && input.apply(edit)
            {
                self.act(Action::EditDocumentFind(input));
            }
            return true;
        }
        match self.app.focus {
            FocusTarget::Pane(pane) => {
                command == ClipboardCommand::Paste && self.paste_in_pane(pane)
            },
            FocusTarget::Content { node, appearance } => {
                self.clipboard_in_page(node, appearance, command, key)
            },
            _ => false,
        }
    }

    pub(super) fn copy_text(&mut self, text: &str) -> bool {
        let wrote = match &mut self.clipboard {
            Ok(clipboard) => clipboard.set_text(text).map_err(|error| error.to_string()),
            Err(why) => Err(why.clone()),
        };
        match wrote {
            Ok(()) => true,
            Err(error) => {
                self.clipboard_refused(&error);
                false
            },
        }
    }

    fn paste_text(&mut self, lines: bool) -> Option<String> {
        let held = match &mut self.clipboard {
            Ok(clipboard) => match clipboard.get_text() {
                Err(ClipboardError::Empty) => Ok(String::new()),
                held => held.map_err(|error| error.to_string()),
            },
            Err(why) => Err(why.clone()),
        };
        match held {
            Ok(text) => Some(pasted(&text, lines)).filter(|text| !text.is_empty()),
            Err(error) => {
                self.clipboard_refused(&error);
                None
            },
        }
    }

    fn clipboard_refused(&mut self, error: &str) {
        tracing::warn!(%error, "the clipboard refused");
        let effects = self.app.refuse_place(format!("clipboard: {error}"));
        self.run_effects(effects);
    }

    fn field_edit(
        &mut self,
        command: ClipboardCommand,
        input: &TextInput,
        secret: bool,
        lines: bool,
    ) -> Option<TextCommand> {
        match command {
            ClipboardCommand::Paste => self.paste_text(lines).map(TextCommand::CommitComposition),
            _ if secret || !input.has_selection() => None,
            ClipboardCommand::Copy => {
                self.copy_text(input.selected_text());
                None
            },
            ClipboardCommand::Cut => self
                .copy_text(input.selected_text())
                .then_some(TextCommand::Backspace),
        }
    }

    fn paste_in_pane(&mut self, pane: crate::panes::PaneId) -> bool {
        if !self.pane_text_in_window(self.input_window) {
            return false;
        }
        let lines = self.renderers.pane_field_holds_lines(pane);
        if let Some(text) = self.paste_text(lines) {
            self.deliver_contributed_ime(&winit::event::Ime::Commit(text));
            self.request_redraw();
        }
        true
    }

    fn clipboard_in_page(
        &mut self,
        node: uuid::Uuid,
        appearance: SurfaceId,
        command: ClipboardCommand,
        key: &WinitKey,
    ) -> bool {
        if !self.controller_drives(&node) {
            return false;
        }
        if self.document_key(node, KeyStroke::new(key)) == Some(true) {
            return true;
        }
        match page_edit(&mut self.content_sessions.pool, appearance, command) {
            Some(PageEdit::Copy(text)) => {
                self.copy_text(&text);
            },
            Some(PageEdit::Cut(text)) => {
                if self.copy_text(&text) {
                    self.document_input(
                        node,
                        SessionInput::Key {
                            key: SessionKey::Delete,
                            state: SessionButtonState::Pressed,
                            modifiers: Default::default(),
                            repeat: false,
                        },
                    );
                }
            },
            Some(PageEdit::Paste { lines }) => {
                if let Some(text) = self.paste_text(lines) {
                    self.document_input(node, SessionInput::Text(text));
                }
            },
            None => {},
        }
        true
    }
}

pub(super) fn page_edit(
    pool: &mut Pool,
    appearance: SurfaceId,
    command: ClipboardCommand,
) -> Option<PageEdit> {
    pool.prepare(&appearance).ok()?;
    let content = pool.placement(&appearance)?.content;
    let session = pool.content(&content)?.document()?.session();
    let note = session
        .as_any_ref()
        .is::<crate::knot_authoring::KnotDocumentSession>();
    let field = session.text_input_state();
    let selected = || session.selected_text().filter(|text| !text.is_empty());
    match command {
        ClipboardCommand::Copy => selected().map(PageEdit::Copy),
        ClipboardCommand::Cut => {
            let held = field.is_some_and(|field| {
                !field.password && field.selection_utf16.0 != field.selection_utf16.1
            });
            (note || held)
                .then(selected)
                .flatten()
                .map(PageEdit::Cut)
        },
        ClipboardCommand::Paste => session.editable_focus().then(|| PageEdit::Paste {
            lines: note || field.is_some_and(|field| field.multiline),
        }),
    }
}

fn pasted(text: &str, lines: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if lines || !text.contains('\n') {
        return text;
    }
    let rows: Vec<&str> = text
        .split('\n')
        .map(str::trim)
        .filter(|row| !row.is_empty())
        .collect();
    let wrapped_address = rows.first().is_some_and(|row| row.contains("://"))
        && rows.iter().skip(1).all(|row| !row.contains("://"))
        && rows.iter().all(|row| !row.contains(char::is_whitespace));
    rows.join(if wrapped_address { "" } else { " " })
}
