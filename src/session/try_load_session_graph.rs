use super::*;

pub(crate) fn try_load_session_graph(
    data_root: &Path,
) -> Result<Option<LoadedSessionGraph>, String> {
    let _writer = crate::session_persistence::SessionWriteLease::acquire(data_root)
        .map_err(|error| format!("session writer lease refused: {error}"))?;
    try_load_session_graph_locked(data_root)
}
