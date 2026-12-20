use super::*;

impl Default for ChromeBlueprint {
    fn default() -> Self {
        Self {
            omnibar: ChromePlacement::Overlay,
            shellbar: ChromePlacement::Docked(ChromeEdge::Right),
            transcript: ChromePlacement::Hidden,
            status: ChromePlacement::Docked(ChromeEdge::Bottom),
        }
    }
}
