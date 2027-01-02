use super::*;

pub(super) fn activity_button(
    mark: &str,
    label: &str,
    name: &str,
    intent: ChromeIntent,
    pressed: Option<bool>,
) -> ChromeView {
    cambium::shell_activity_control(
        mark,
        label,
        name,
        cambium::ShellControl {
            pressed,
            ..Default::default()
        },
        move |_: &mut ChromeState, _: PointerClick| intent.clone(),
    )
}

impl ChromeSurfaces {
    /// Use the retained control order inside each group. Labels are presentation,
    /// not stable command identifiers.
    pub(super) fn activity_control(
        &self,
        node: genet_scripted_dom::NodeId,
    ) -> Option<crate::controls::places::Role> {
        use crate::panes::{RailCommand, RailGroup, activity_entries};
        let root = self.runner.window_root(*self.projections.first()?)?;
        let dom = self.dom.borrow();
        let index = dom
            .all_with_class(root, "shell-activity-control")
            .iter()
            .position(|n| *n == node)?;
        let s = self.runner.state();
        let entries = activity_entries(&s.project);
        let ids = [RailGroup::Stage, RailGroup::Tools, RailGroup::Footer]
            .into_iter()
            .flat_map(|group| {
                entries
                    .iter()
                    .filter(move |entry| entry.group == group)
                    .map(|entry| match entry.command {
                        RailCommand::Pane(id) => Some(id.into()),
                        _ => None,
                    })
                    .chain(
                        s.personal
                            .pinned()
                            .filter(move |_| {
                                group == RailGroup::Tools
                                    && crate::controls::places::admitted(&s.project)
                            })
                            .map(|(role, _)| Some(role)),
                    )
            });
        ids.skip(index).next().flatten()
    }

    pub(crate) fn activity_cue(&mut self, rect: Option<crate::surface::Rect>) {
        if self.runner.state().activity_cue != rect {
            self.runner.update(|s| s.activity_cue = rect);
        }
    }

    pub(crate) fn held_activity_menu(&mut self) -> bool {
        let Some(id) = self
            .focused_control()
            .and_then(|n| self.activity_control(n))
        else {
            return false;
        };
        self.activity_menu(id, None);
        true
    }

    pub(crate) fn activity_menu(&mut self, id: crate::controls::places::Role, y: Option<f32>) {
        let y = y
            .or_else(|| {
                let root = self.runner.window_root(self.projections[0])?;
                self.layouts[0]
                    .placed_rect(&self.dom.borrow(), root, self.focused_control()?)
                    .map(|r| r.1)
            })
            .unwrap_or_default()
            / self.window_scale(0);
        self.menu_opener = self.focused_control();
        self.runner.update(|s| {
            s.menu = Some(ChromeMenu::Activity(id, y as u32));
            s.menu_selected = 0;
        });
        // The normal click path settles focus after opening a menu. Context
        // actions arrive outside it; leaving focus on the button would make
        // the next sync dismiss the popup as a focus departure.
        self.settle_menu_keys();
    }
}
