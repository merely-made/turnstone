use crate::research_storage::SourceReadError as HostError;
use std::path::Path;

const PREFIX: &str = "turnstone/source-capture-request/v1/";

pub(super) fn key(request: uuid::Uuid) -> String {
    format!("{PREFIX}{request}")
}

pub(super) fn refusal(key: &str) -> String {
    crate::old_form::refusal(
        Path::new(key),
        "a plain-text capture receipt, before sealed capture",
    )
}

pub(super) fn keys(store: &mut dyn eidetic::Store) -> Result<Vec<String>, HostError> {
    let mut keys = pollster::block_on(store.list(PREFIX))
        .map_err(HostError::from)
        .map_err(|error| {
            crate::research_storage::SourceReadError::from(error)
                .context("capture recovery inventory")
        })?;
    keys.sort();
    Ok(keys)
}
