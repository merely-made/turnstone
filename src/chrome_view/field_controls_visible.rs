use super::*;

pub(super) fn field_controls_visible(state: &ChromeState) -> bool {
    !state.open && state.decision.is_none() && state.menu.is_none() && state.shellbar_visible
}
