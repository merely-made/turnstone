use super::*;

impl Default for ShellbarConfig {
    fn default() -> Self {
        Self {
            placement: ChromePlacement::Docked(ChromeEdge::Right),
            visible: true,
        }
    }
}
