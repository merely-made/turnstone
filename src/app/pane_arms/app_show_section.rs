// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl App {
    /// Overview with `section` in view (D15: `Ctrl+J` is Overview at
    /// Downloads). Reuses an Overview in the active space that composes the
    /// section; otherwise summons one, whose default composition is Downloads.
    pub(in super::super) fn show_overview_section(&mut self, section: &'static str) -> Vec<Effect> {
        let composes = |content: &PaneContent| {
            matches!(content, PaneContent::Gloss(cfg) if cfg.sections.iter().any(|id| id == section))
        };
        let space = self
            .active_pane
            .and_then(|pane| self.space_of(pane))
            .unwrap_or(SpaceRef::Primary);
        let existing = self.space(space).and_then(|layout| {
            layout
                .iter_leaves()
                .find_map(|(id, content, _)| composes(content).then_some(id))
        });
        let effects = match existing {
            Some(pane) => {
                self.reveal_pane(pane);
                vec![Effect::Redraw]
            },
            None => self.summon_pane(PaneKindId::new(kind::GLOSS)),
        };
        self.section_reveal = self
            .active_pane
            .filter(|pane| self.pane_content(*pane).is_some_and(composes))
            .map(|pane| (pane, section));
        effects
    }

    /// The section `pane` should scroll to; it stays pending until cleared.
    pub(crate) fn section_reveal(&self, pane: PaneId) -> Option<&'static str> {
        self.section_reveal
            .and_then(|(target, section)| (target == pane).then_some(section))
    }

    pub(crate) fn clear_section_reveal(&mut self) {
        self.section_reveal = None;
    }
}
