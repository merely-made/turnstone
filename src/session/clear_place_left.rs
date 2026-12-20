use super::*;

pub fn clear_place_left(session_dir: &Path) -> Result<bool, PlaceSidecarError> {
    match std::fs::remove_file(session_dir.join(PLACE_LEFT_FILE)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}
