use super::*;

impl From<serde_json::Error> for PlaceSidecarError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}
