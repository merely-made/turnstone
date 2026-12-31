use super::*;
use crate::panes::named::history::menu::{HOLD_MS, SLOP};
use std::time::{Duration, Instant};

pub(super) struct Press {
    direction: Option<HistoryDirection>,
    target:Option<super::personal::Target>,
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
        if self.runner.state().personal.compass.style.is_some(){
            let target=self.personal_at(x,y)?;
            return (target.id=="navigation").then(||HistoryDirection::BOTH[target.member]);
        }
        let scale = self.window_scale(0);
        let (x, y) = (x / scale, y / scale);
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
            direction:Some(direction),
            target:self.personal_at(x,y),
            touch,
            origin: (x, y),
            deadline: Some(Instant::now() + Duration::from_millis(HOLD_MS)),
        });
    }

    pub(crate) fn start_button(&mut self,touch:Option<u64>,x:f32,y:f32,secondary:bool)->Option<ChromeIntent>{
        let target=self.personal_at(x,y)?;
        if target.id=="navigation"{return None;}
        if secondary {
            return Some(if target.binding.secondary.is_empty(){ChromeIntent::Customize(target.id)}
                else{ChromeIntent::Named(target.binding.secondary)});
        }
        self.history_press=Some(Press{direction:None,target:Some(target),origin:(x,y),touch,
            deadline:Some(Instant::now()+Duration::from_millis(HOLD_MS))});
        Some(ChromeIntent::MenuChanged)
    }

    pub(crate) fn take_held_command(&mut self)->Option<String>{self.held_command.take()}

    pub(crate) fn move_history(&mut self, touch: Option<u64>, x: f32, y: f32) -> bool {
        let Some(p) = self.history_press.as_ref().filter(|p| p.touch == touch) else {
            return false;
        };
        if (x - p.origin.0).hypot(y - p.origin.1) > SLOP * self.window_scale(0)
            || (p.target.is_some() && p.target!=self.personal_at(x,y)) {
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
        let p=self.history_press.as_ref()?;
        if p.direction.is_none() && p.target.as_ref()?.binding.hold.is_empty(){return None;}
        p.deadline
    }

    pub(crate) fn poll_history(&mut self, now: Instant) -> bool {
        if !self.history_deadline().is_some_and(|t|now>=t){return false;}
        let Some(p)=&self.history_press else{return false;};
        if p.target.is_some() && self.personal_at(p.origin.0,p.origin.1)!=p.target{
            self.cancel_history();return false;
        }
        let direction=p.direction;
        let hold=p.target.as_ref().map(|t|t.binding.hold.clone()).unwrap_or_default();
        self.cancel_history();
        if !hold.is_empty(){self.held_command=Some(hold);}
        else if let Some(direction)=direction{self.open_history_menu(direction);}
        true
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
        if let Some(id)=self.take_held_command(){return Some(ChromeIntent::Named(id));}
        if press.deadline.is_some(){
            if let Some(direction)=press.direction {
                if self.history_at(x,y)==Some(direction){
                    return Some(ChromeIntent::Scope(crate::scope_navigation::ScopeCommand::Navigate(direction.scope())));
                }
            }else if let Some(target)=press.target{
                return Some(ChromeIntent::Named(target.binding.command));
            }
        }
        Some(ChromeIntent::MenuChanged)
    }
}
