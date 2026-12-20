use super::*;

pub(super) fn scope_chrome_intent(
    state: &mut ChromeState,
    command: crate::scope_navigation::ScopeCommand,
) -> ChromeIntent {
    if let crate::scope_navigation::ScopeCommand::Hint(hint) = command {
        state.scope_controls.hint = hint;
        ChromeIntent::MenuChanged
    } else {
        ChromeIntent::Scope(command)
    }
}
