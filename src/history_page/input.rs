use inker::SessionModifiers;
use winit::keyboard::{Key, NamedKey};

use super::HistoryPageAction;
use crate::action::Action;
use crate::app::App;
use crate::shell_services::BrowserCommand;

#[derive(Debug, PartialEq)]
pub(crate) enum PageKey {
    Do(Action),
    Take,
    Pass,
}

pub(crate) fn page_key(
    app: &mut App,
    key: &Key,
    held: SessionModifiers,
    chord: Option<BrowserCommand>,
    edits_text: bool,
) -> PageKey {
    if !app.history_page.open || app.document_find.open {
        return PageKey::Pass;
    }
    let typing = app.omnibar.open;
    match chord {
        Some(BrowserCommand::NewTile) => return PageKey::Do(Action::NewTile),
        Some(BrowserCommand::Address) => {
            app.history_page.focused_control = None;
            return PageKey::Do(Action::OmnibarOpen { command: false });
        },
        Some(BrowserCommand::Commands) if !typing => {
            return PageKey::Do(Action::OmnibarOpen { command: true });
        },
        Some(BrowserCommand::NewWindow) if !typing => return PageKey::Do(Action::NewWindow),
        _ => {},
    }
    let page = |action| PageKey::Do(Action::HistoryPage(action));
    let plain = !held.control && !held.alt && !held.meta;
    let focused = app.history_page.focused_control.is_some();
    match key {
        Key::Named(NamedKey::Escape) => return PageKey::Do(Action::OmnibarClose),
        Key::Named(NamedKey::Tab) if plain => {
            return page(HistoryPageAction::StepFocus(if held.shift { -1 } else { 1 }));
        },
        Key::Named(NamedKey::Enter) if focused => {
            return page(HistoryPageAction::ActivateFocused);
        },
        Key::Character(text) if focused && plain && text.as_str() == " " => {
            return page(HistoryPageAction::ActivateFocused);
        },
        Key::Named(NamedKey::ArrowDown) if focused && plain => {
            return page(HistoryPageAction::StepFocus(1));
        },
        Key::Named(NamedKey::ArrowUp) if focused && plain => {
            return page(HistoryPageAction::StepFocus(-1));
        },
        _ => {},
    }
    if !typing {
        return PageKey::Take;
    }
    if edits_text {
        app.history_page.focused_control = None;
    }
    PageKey::Pass
}

pub(crate) fn covers(app: &App, (w, h): (u32, u32), (x, y): (f32, f32)) -> bool {
    if !app.history_page.open || app.history_page_read_pane().is_some() {
        return false;
    }
    let area =
        crate::chrome_view::workspace_area(app.shell_chrome_config(), true, w.max(1), h.max(1));
    x >= area.x && x < area.x + area.w && y >= area.y && y < area.y + area.h
}
