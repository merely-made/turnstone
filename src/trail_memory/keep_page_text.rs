use super::*;

pub(super) fn keep_page_text(_store: &FjallStore, url: &str, _text: &str) {
    tracing::debug!(%url, "trail memory: ordinary page text withheld under L1");
}
