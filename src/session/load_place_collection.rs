use super::*;

pub(crate) fn load_place_collection(
    directory: &Path,
) -> Result<Option<crate::place::PlaceCollectionVersion>, String> {
    let bytes = match std::fs::read(directory.join(PLACE_COLLECTION_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read saved collection choice: {error}")),
    };
    let saved: PlaceCollectionSidecar = serde_json::from_slice(&bytes)
        .map_err(|error| format!("decode saved collection choice: {error}"))?;
    if saved.version != 1 {
        return Err(format!(
            "unsupported collection choice version {}",
            saved.version
        ));
    }
    Ok(saved.selection)
}
