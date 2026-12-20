use super::*;

pub fn load_place_left(
    session_dir: &Path,
) -> Result<Option<crate::place::PlaceLeftSummary>, PlaceSidecarError> {
    let bytes = match std::fs::read(session_dir.join(PLACE_LEFT_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let marker: PlaceLeftMarkerV1 = serde_json::from_slice(&bytes)?;
    if marker.version != PLACE_LEFT_MARKER_VERSION {
        return Err(PlaceSidecarError::UnsupportedVersion(marker.version));
    }
    Ok(Some(crate::place::PlaceLeftSummary {
        graph_nodes: marker.graph_nodes,
        chat_messages: marker.chat_messages,
        members: marker.members,
    }))
}
