#[cfg(feature = "product")]
use scenomise::host_dataset::{HostDatasetV1, parse_host_dataset};
use scenomise::host_dataset::{HostDatasetV2, parse_host_history};
use web_sys::Element;

pub(crate) const DATASET_ATTRIBUTE: &str = "data-dataset";
pub(crate) const DATASET_ERROR_ATTRIBUTE: &str = "data-dataset-error";

fn supplied_text(root: &Element) -> Option<Result<String, String>> {
    if let Some(error) = root.get_attribute(DATASET_ERROR_ATTRIBUTE) {
        return Some(Err(format!("Dataset refused: {error}")));
    }
    root.get_attribute(DATASET_ATTRIBUTE).map(Ok)
}

#[cfg(feature = "product")]
pub(crate) fn supplied(root: &Element) -> Option<Result<HostDatasetV1, String>> {
    Some(supplied_text(root)?.and_then(|text| {
        parse_host_dataset(&text).map_err(|error| format!("Dataset refused: {error}"))
    }))
}

pub(crate) fn supplied_history(root: &Element) -> Option<Result<HostDatasetV2, String>> {
    Some(supplied_text(root)?.and_then(|text| {
        parse_host_history(&text).map_err(|error| format!("Dataset refused: {error}"))
    }))
}
