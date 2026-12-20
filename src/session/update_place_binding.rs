use super::*;

pub fn update_place_binding(
    session_dir: &Path,
    binding: &PlaceBindingV1,
) -> Result<bool, PlaceSidecarError> {
    if !place_binding_path(session_dir).exists() {
        return Ok(false);
    }
    save_place_binding(session_dir, binding)?;
    Ok(true)
}
