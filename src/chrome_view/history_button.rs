use super::*;
use crate::panes::named::history::menu::{HOLD_MS, SLOP};
use std::time::{Duration, Instant};

pub(super) struct Press {
    direction: HistoryDirection,
    touch: Option<u64>,
    origin: (f32, f32),
    // None means consumed: keep ownership through release, including
    // when the user dismisses the popup with Escape before lifting.
    deadline: Option<Instant>,
}

impl ChromeSurfaces {
    pub(super) fn history_control(
        &self,
        direction: HistoryDirection,
    ) -> Option<genet_scripted_dom::NodeId> {
        let controls = &self.runner.state().scope_controls;
        match direction {
            HistoryDirection::Back => controls.back.as_ref()?,
            HistoryDirection::Forward => controls.forward.as_ref()?,
        };
        let root = self.runner.window_root(*self.projections.first()?)?;
        let dom = self.dom.borrow();
        let group = *dom.all_with_class(root, direction.class()).first()?;
        dom.all_with_class(group, "shell-control").first().copied()
    }

    pub(super) fn history_direction(
        &self,
        node: genet_scripted_dom::NodeId,
    ) -> Option<HistoryDirection> {
        HistoryDirection::BOTH
            .into_iter()
            .find(|&d| self.history_control(d) == Some(node))
    }

    pub(crate) fn history_at(&self, x: f32, y: f32) -> Option<HistoryDirection> {
        let root = self.runner.window_root(*self.projections.first()?)?;
        HistoryDirection::BOTH.into_iter().find(|&direction| {
            self.history_control(direction)
                .and_then(|node| self.layouts[0].placed_rect(&self.dom.borrow(), root, node))
                .is_some_and(|(l, t, w, h)| x >= l && y >= t && x < l + w && y < t + h)
        })
    }

    pub(crate) fn held_history_menu(&mut self) -> bool {
        let Some(direction) = self
            .focused_control()
            .and_then(|node| self.history_direction(node))
        else {
            return false;
        };
        self.open_history_menu(direction);
        true
    }

    pub(crate) fn history_menu_shown(&self) -> bool {
        matches!(self.runner.state().menu, Some(ChromeMenu::History(_)))
    }

    pub(crate) fn open_history_menu(&mut self, direction: HistoryDirection) {
        let Some(node) = self.history_control(direction) else {
            return;
        };
        self.cancel_history();
        self.menu_opener = Some(node);
        // Build one snapshot on the next app sync, including for accessibility
        // context actions which don't borrow App here.
        self.runner.update(|s| {
            s.menu = Some(ChromeMenu::History(direction));
            s.menu_selected = 0;
            s.history_rows.clear();
        });
    }

    pub(crate) fn start_history(
        &mut self,
        direction: HistoryDirection,
        touch: Option<u64>,
        x: f32,
        y: f32,
    ) {
        self.history_press = Some(Press {
            direction,
            touch,
            origin: (x, y),
            deadline: Some(Instant::now() + Duration::from_millis(HOLD_MS)),
        });
    }

    pub(crate) fn move_history(&mut self, touch: Option<u64>, x: f32, y: f32) -> bool {
        let Some(p) = self.history_press.as_ref().filter(|p| p.touch == touch) else {
            return false;
        };
        if (x - p.origin.0).hypot(y - p.origin.1) > SLOP * self.window_scale(0) {
            self.cancel_history();
        }
        true
    }

    pub(crate) fn cancel_history(&mut self) -> bool {
        self.history_press
            .as_mut()
            .and_then(|p| p.deadline.take())
            .is_some()
    }

    pub(crate) fn history_deadline(&self) -> Option<Instant> {
        self.history_press.as_ref()?.deadline
    }

    pub(crate) fn poll_history(&mut self, now: Instant) -> bool {
        if let Some(press) = self.history_press.as_mut()
            && press.deadline.is_some_and(|t| now >= t)
        {
            let direction = press.direction;
            press.deadline = None;
            self.open_history_menu(direction);
            return true;
        }
        false
    }

    /// None routes elsewhere. Only an unconsumed short press on the
    /// original control navigates. All other owned releases only repaint.
    pub(crate) fn release_history(
        &mut self,
        touch: Option<u64>,
        x: f32,
        y: f32,
    ) -> Option<ChromeIntent> {
        if !self.move_history(touch, x, y) {
            return None;
        }
        self.poll_history(Instant::now());
        let press = self.history_press.take()?;
        Some(
            if press.deadline.is_some() && self.history_at(x, y) == Some(press.direction) {
                ChromeIntent::Scope(crate::scope_navigation::ScopeCommand::Navigate(
                    press.direction.scope(),
                ))
            } else {
                ChromeIntent::MenuChanged
            },
        )
    }
}
