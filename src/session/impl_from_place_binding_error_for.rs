use super::*;

impl From<PlaceBindingError> for PlaceSidecarError {
    fn from(error: PlaceBindingError) -> Self {
        Self::Binding(error)
    }
}
