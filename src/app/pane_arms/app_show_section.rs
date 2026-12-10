// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl App {
    /// Overview with `section` in view (D15: `Ctrl+J` is Overview at
    /// Downloads; D47: `Ctrl+H` is Overview at Recent). Reuses an Overview in
    /// the active space that composes the section; otherwise summons one,
    /// whose default composition is Downloads. `on_summon` names the sections
    /// a freshly summoned Overview gains ahead of its default ones, so the
    /// section asked for is there to scroll to; an Overview already open is
    /// never changed.
    pub(in super::super) fn show_overview_section(
        &mut self,
        section: &'static str,
        on_summon: &[&'static str],
    ) -> Vec<Effect> {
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
            None => {
                let effects = self.summon_pane(PaneKindId::new(kind::GLOSS));
                self.compose_summoned_overview(on_summon);
                effects
            },
        };
        self.section_reveal = self
            .active_pane
            .filter(|pane| self.pane_content(*pane).is_some_and(composes))
            .map(|pane| (pane, section));
        effects
    }

    /// Put `sections` at the front of the Overview just summoned (the active
    /// pane), skipping any it already composes.
    fn compose_summoned_overview(&mut self, sections: &[&'static str]) {
        let Some(pane) = self.active_pane else {
            return;
        };
        let Some(space) = self.space_of(pane) else {
            return;
        };
        let Some(cfg) = self
            .space_mut(space)
            .and_then(|layout| layout.content_mut(pane))
            .and_then(|content| content.composition_mut())
        else {
            return;
        };
        let missing: Vec<String> = sections
            .iter()
            .filter(|id| !cfg.sections.iter().any(|have| have == *id))
            .map(|id| id.to_string())
            .collect();
        cfg.sections.splice(0..0, missing);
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
