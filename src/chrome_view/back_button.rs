use super::*;
use crate::panes::named::history::menu::{HOLD_MS, SLOP};
use std::time::{Duration, Instant};

pub(super) struct Press {
    touch: Option<u64>,
    origin: (f32, f32),
    // None means consumed: keep ownership through release, including
    // when the user dismisses the popup with Escape before lifting.
    deadline: Option<Instant>,
}

impl ChromeSurfaces {
    pub(super) fn back_control(&self) -> Option<genet_scripted_dom::NodeId> {
        self.runner.state().scope_controls.back.as_ref()?;
        let root = self.runner.window_root(*self.projections.first()?)?;
        let dom = self.dom.borrow();
        let group = *dom.all_with_class(root, "scope-back").first()?;
        dom.all_with_class(group, "shell-control").first().copied()
    }

    pub(crate) fn over_back(&self, x: f32, y: f32) -> bool {
        let Some(node) = self.back_control() else {
            return false;
        };
        let Some(root) = self.runner.window_root(self.projections[0]) else {
            return false;
        };
        self.layouts[0]
            .placed_rect(&self.dom.borrow(), root, node)
            .is_some_and(|(l, t, w, h)| x >= l && y >= t && x < l + w && y < t + h)
    }

    pub(crate) fn held_back_menu(&mut self) -> bool {
        if self
            .back_control()
            .is_some_and(|n| self.focused_control() == Some(n))
        {
            self.open_back_menu();
            return true;
        }
        false
    }

    pub(crate) fn back_menu_shown(&self) -> bool {
        self.runner.state().menu == Some(ChromeMenu::Back)
    }

    pub(crate) fn open_back_menu(&mut self) {
        let Some(node) = self.back_control() else {
            return;
        };
        self.cancel_back();
        self.menu_opener = Some(node);
        // Build the snapshot once on the next app sync, including for
        // accessibility context actions which don't borrow App here.
        self.runner.update(|s| {
            s.menu = Some(ChromeMenu::Back);
            s.menu_selected = 0;
            s.back_rows.clear();
        });
    }

    pub(crate) fn start_back(&mut self, touch: Option<u64>, x: f32, y: f32) {
        self.back_press = Some(Press {
            touch,
            origin: (x, y),
            deadline: Some(Instant::now() + Duration::from_millis(HOLD_MS)),
        });
    }

    pub(crate) fn move_back(&mut self, touch: Option<u64>, x: f32, y: f32) -> bool {
        let Some(p) = self.back_press.as_ref().filter(|p| p.touch == touch) else {
            return false;
        };
        if (x - p.origin.0).hypot(y - p.origin.1) > SLOP * self.window_scale(0) {
            self.cancel_back();
        }
        true
    }

    pub(crate) fn cancel_back(&mut self) -> bool {
        self.back_press
            .as_mut()
            .and_then(|p| p.deadline.take())
            .is_some()
    }

    pub(crate) fn back_deadline(&self) -> Option<Instant> {
        self.back_press.as_ref()?.deadline
    }

    pub(crate) fn poll_back(&mut self, now: Instant) -> bool {
        if self.back_deadline().is_some_and(|t| now >= t) {
            self.cancel_back();
            self.open_back_menu();
            return true;
        }
        false
    }

    /// None routes elsewhere. Only an unconsumed short press activates Back.
    pub(crate) fn release_back(&mut self, touch: Option<u64>, x: f32, y: f32) -> Option<bool> {
        if !self.move_back(touch, x, y) {
            return None;
        }
        self.poll_back(Instant::now());
        Some(self.back_press.take()?.deadline.is_some() && self.over_back(x, y))
    }
}
