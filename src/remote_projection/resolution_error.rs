use super::*;

pub(super) fn resolution_error(error: ResolutionError) -> String {
    format!("could not resolve Turnstone presentation: {error:?}")
}
