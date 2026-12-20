use super::*;

impl ShellChromeConfig {
    pub fn layout_scale(&self, slot: usize) -> f32 {
        crate::ui::clean_scale(self.layout_scales.get(&slot).copied().unwrap_or(1.0))
    }

    pub fn apply_blueprint(&mut self, blueprint: &ChromeBlueprint) {
        self.omnibar.placement = blueprint.omnibar.clone();
        self.shellbar.placement = blueprint.shellbar.clone();
        self.shellbar.visible = !matches!(blueprint.shellbar, ChromePlacement::Hidden);
        self.transcript_placement = blueprint.transcript.clone();
    }

    pub fn set_shellbar_edge(&mut self, edge: ChromeEdge) {
        self.shellbar.placement = ChromePlacement::Docked(edge);
    }

    pub fn projects_omnibar(&self) -> bool {
        !matches!(
            self.omnibar.placement,
            ChromePlacement::Hidden | ChromePlacement::Pane(_)
        )
    }

    pub fn projects_shellbar(&self) -> bool {
        self.shellbar.visible
            && !matches!(
                self.shellbar.placement,
                ChromePlacement::Hidden | ChromePlacement::Pane(_)
            )
    }
}
