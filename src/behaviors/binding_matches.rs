use super::*;

pub(super) fn binding_matches(app: &App, origin: crate::host_journal::RuntimeOrigin) -> bool {
    app.behavior_execution_origin() == Some(origin)
}
