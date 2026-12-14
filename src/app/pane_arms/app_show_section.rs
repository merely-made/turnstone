// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl App {
    /// Overview with `section` in view (D15: `Ctrl+J` is Overview at
    /// Downloads; D47: `Ctrl+H` is Overview at Recent). A space holds one
    /// Overview (D63), so the Overview the active space already has is
    /// revealed wherever it sits, and gains `section` at the front of its
    /// sections when it did not compose it; nothing else in its composition
    /// changes. With none open, one is summoned, and `on_summon` names the
    /// sections it gains ahead of its default ones, so the section asked for
    /// is there to scroll to.
    pub(in super::super) fn show_overview_section(
        &mut self,
        section: &'static str,
        on_summon: &[&'static str],
    ) -> Vec<Effect> {
        let space = self
            .active_pane
            .and_then(|pane| self.space_of(pane))
            .unwrap_or(SpaceRef::Primary);
        let existing = self.space(space).and_then(|layout| {
            layout
                .iter_leaves()
                .find_map(|(id, content, _)| matches!(content, PaneContent::Gloss(_)).then_some(id))
        });
        let effects = match existing {
            Some(pane) => {
                let added = self.compose_overview(pane, &[section]);
                self.reveal_pane(pane);
                if added {
                    vec![Effect::SaveSession, Effect::Redraw]
                } else {
                    vec![Effect::Redraw]
                }
            },
            None => {
                let effects = self.summon_pane(PaneKindId::new(kind::GLOSS));
                if let Some(pane) = self.active_pane {
                    self.compose_overview(pane, on_summon);
                }
                effects
            },
        };
        self.section_reveal = self
            .active_pane
            .filter(|pane| {
                matches!(self.pane_content(*pane), Some(PaneContent::Gloss(cfg))
                    if cfg.sections.iter().any(|id| id == section))
            })
            .map(|pane| (pane, section));
        effects
    }

    /// Put the `sections` `pane` does not compose at the front of its
    /// sections; whether any was added.
    fn compose_overview(&mut self, pane: PaneId, sections: &[&'static str]) -> bool {
        let Some(space) = self.space_of(pane) else {
            return false;
        };
        let Some(cfg) = self
            .space_mut(space)
            .and_then(|layout| layout.content_mut(pane))
            .and_then(|content| content.composition_mut())
        else {
            return false;
        };
        let missing: Vec<String> = sections
            .iter()
            .filter(|id| !cfg.sections.iter().any(|have| have == *id))
            .map(|id| id.to_string())
            .collect();
        let added = !missing.is_empty();
        cfg.sections.splice(0..0, missing);
        added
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
