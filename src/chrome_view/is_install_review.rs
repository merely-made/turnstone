use super::*;

pub(crate) fn is_install_review(s: &Suggestion) -> bool {
    matches!(
        s,
        Suggestion::Act {
            action: crate::action::Action::ConfirmInstallDenizen,
            ..
        }
    )
}
