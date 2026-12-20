use super::*;

pub fn remove_place_binding(session_dir: &Path) -> Result<bool, PlaceSidecarError> {
    match std::fs::remove_file(session_dir.join(crate::place::rendezvous::RENDEZVOUS_FILE)) {
        Ok(()) => {},
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => return Err(error.into()),
    }
    match std::fs::remove_file(place_binding_path(session_dir)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}
