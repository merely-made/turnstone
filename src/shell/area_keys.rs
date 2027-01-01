use super::Shell;
use super::frame_keys::HeaderFocus;
use crate::app::sites::Command;
use crate::chrome_view::{AreaKey, ChromeArea, ChromeIntent};
use crate::panes::kind;
use crate::surface::FocusTarget;
use winit::keyboard::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Area {
    Page,
    Chrome(ChromeArea),
    Tabs,
}

impl Area {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Chrome(area) => area.name(),
            Self::Tabs => "tabs",
        }
    }

    pub(super) fn holder<T>(self, page: Option<T>, tabs: Option<T>) -> Option<T> {
        match self {
            Self::Page => page,
            Self::Chrome(_) => None,
            Self::Tabs => tabs,
        }
    }
}

const ROUND: [Area; 5] = [
    Area::Page,
    Area::Chrome(ChromeArea::Toolbar),
    Area::Chrome(ChromeArea::Rail),
    Area::Chrome(ChromeArea::Tiles),
    Area::Tabs,
];

fn following(from: Area, forward: bool) -> impl Iterator<Item = Area> {
    let count = ROUND.len();
    let at = ROUND.iter().position(|area| *area == from).unwrap_or(0);
    (1..=count).map(move |step| ROUND[(at + if forward { step } else { count - step }) % count])
}

fn goes_elsewhere(intent: &ChromeIntent) -> bool {
    matches!(
        intent,
        ChromeIntent::Address
            | ChromeIntent::AllPanes
            | ChromeIntent::OpenMere(_)
            | ChromeIntent::Activity(..)
            | ChromeIntent::FitGraph
            | ChromeIntent::WorkspaceMap(_)
            | ChromeIntent::ActivateView(_)
            | ChromeIntent::ReadMember(_)
            | ChromeIntent::RevealMember(_)
            | ChromeIntent::FocusCard(_)
            | ChromeIntent::Connection(_)
    )
}

fn opened_kind(intent: &ChromeIntent) -> Option<String> {
    match intent {
        ChromeIntent::Tool(kind) => Some(kind.clone()),
        ChromeIntent::Downloads => Some(kind::GLOSS.to_owned()),
        ChromeIntent::Site(Command::Show(_)) => Some(kind::SETTINGS.to_owned()),
        ChromeIntent::ResourceNeighborhood => Some(kind::RESOURCE_NEIGHBORHOOD.to_owned()),
        _ => None,
    }
}

impl Shell {
    pub(super) fn held_area(&self, slot: usize) -> Area {
        match self.outer_focus.as_ref().filter(|held| held.slot == slot) {
            None => Area::Page,
            Some(held) => held.area.map_or(Area::Tabs, Area::Chrome),
        }
    }

    pub(super) fn next_area(&mut self, slot: usize, size: (u32, u32), forward: bool) {
        for area in following(self.held_area(slot), forward) {
            let entered = match area {
                Area::Page => {
                    self.leave_frame_focus();
                    true
                },
                Area::Chrome(area) => slot == 0 && self.enter_chrome_area(area),
                Area::Tabs => self.prepare_outer(slot, size) && self.enter_frame_focus(slot, None),
            };
            if entered {
                return;
            }
        }
    }

    fn enter_chrome_area(&mut self, area: ChromeArea) -> bool {
        let entered = self.chrome.enter_area(area, None);
        if entered {
            self.focus_from_keys = true;
            self.hold_header_focus(0, Some(area));
        }
        entered
    }

    pub(super) fn hold_header_focus(&mut self, slot: usize, area: Option<ChromeArea>) {
        let session = *self.app.session_id.as_uuid();
        let held = self.outer_focus.take();
        if let Some(held) = &held
            && (held.slot != slot || held.area.is_some() != area.is_some())
        {
            self.clear_header_focus(held);
        }
        let held = held.filter(|held| held.slot == slot && held.session == session);
        self.outer_focus = Some(match held {
            Some(held) => HeaderFocus { area, ..held },
            None => HeaderFocus {
                slot,
                session,
                area,
                return_focus: self.app.focus,
                return_pane: self.app.active_pane,
            },
        });
        let window = match slot {
            0 => self.window.as_ref(),
            _ => self
                .lens_windows
                .values()
                .find(|lens| lens.ordinal + 1 == slot)
                .map(|lens| &lens.window),
        };
        if let Some(window) = window {
            window.set_ime_allowed(false);
        }
        self.request_redraw();
    }

    pub(super) fn clear_header_focus(&mut self, held: &HeaderFocus) {
        if held.area.is_some() {
            self.chrome.leave_area();
        } else if let Some(frame) = self.outer_frames.borrow_mut().get_mut(&held.slot) {
            frame.focus_control(None);
        }
    }

    pub(super) fn deliver_area_key(&mut self, key: &Key) -> bool {
        let held = [self.ctrl, self.alt, self.meta];
        let chord =
            matches!(key, Key::Character(_)) && held.iter().filter(|held| **held).count() == 1;
        if chord || self.browser_command(key).is_some() {
            self.leave_frame_focus();
            return false;
        }
        let Some(event) = self.cambium_key(key) else {
            return true;
        };
        match self.chrome.area_key(event) {
            AreaKey::Moved => {},
            AreaKey::Left => self.leave_frame_focus(),
            AreaKey::Pressed(intents) => self.deliver_chrome_keys(intents),
        }
        self.request_redraw();
        true
    }

    pub(super) fn deliver_chrome_keys(&mut self, intents: Vec<ChromeIntent>) {
        let mut leaves = false;
        for intent in intents {
            let opened = opened_kind(&intent);
            leaves |= goes_elsewhere(&intent);
            super::input::dispatch_primary_chrome_press(self, Some(intent));
            leaves |= opened.is_some_and(|kind| self.enter_opened_pane(&kind));
        }
        if self.chrome.area().is_none() {
            return;
        }
        if leaves {
            self.retire_frame_focus(0);
        } else if let Some(held) = &mut self.outer_focus {
            held.return_focus = self.app.focus;
            held.return_pane = self.app.active_pane;
        }
    }

    fn enter_opened_pane(&mut self, kind: &str) -> bool {
        let opened = self.app.active_pane.filter(|pane| {
            let content = self.app.pane_content(*pane);
            content.is_some_and(|content| content.kind_id().as_str() == kind)
        });
        if let Some(pane) = opened {
            self.app.focus = FocusTarget::Pane(pane);
        }
        opened.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_round_visits_every_area_once_both_ways() {
        let ahead: Vec<_> = following(Area::Page, true).collect();
        assert_eq!(ahead[..4], ROUND[1..]);
        assert_eq!(ahead[4], Area::Page);
        let back: Vec<_> = following(Area::Page, false).collect();
        assert_eq!(back[0], Area::Tabs);
        assert_eq!(back[3], Area::Chrome(ChromeArea::Toolbar));
        assert_eq!(back[4], Area::Page);
        assert_eq!(following(Area::Tabs, true).next(), Some(Area::Page));
    }

    #[test]
    fn only_the_area_with_the_keys_marks_a_control() {
        for (area, marked) in [
            (Area::Page, Some("field")),
            (Area::Tabs, Some("tab")),
            (Area::Chrome(ChromeArea::Rail), None),
        ] {
            assert_eq!(area.holder(Some("field"), Some("tab")), marked);
        }
    }

    #[test]
    fn a_press_that_shows_another_place_gives_the_keys_away() {
        assert!(goes_elsewhere(&ChromeIntent::Address));
        assert!(goes_elsewhere(&ChromeIntent::Activity(
            kind::GRAPH.into(),
            crate::panes::ActivityPlacement::Base
        )));
        assert!(!goes_elsewhere(&ChromeIntent::Reload));
        assert!(!goes_elsewhere(&ChromeIntent::MenuChanged));
        assert_eq!(opened_kind(&ChromeIntent::MenuChanged), None);
        for (intent, kind) in [
            (ChromeIntent::Downloads, kind::GLOSS),
            (ChromeIntent::Tool(kind::SETTINGS.into()), kind::SETTINGS),
        ] {
            assert_eq!(opened_kind(&intent).as_deref(), Some(kind));
        }
    }
}
