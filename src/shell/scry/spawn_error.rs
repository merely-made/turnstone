use super::*;

pub(super) fn spawn_error(stage: &str, error: impl std::fmt::Display) -> SurfaceError {
    SurfaceError::SpawnFailed(format!("Scry could not {stage}: {error}"))
}
