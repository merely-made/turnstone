use super::*;

pub(super) fn saved_target(key: &Key, text_hash: &str) -> Target {
    Target {
        key: key.clone(),
        text_hash: text_hash.to_owned(),
        selector: None,
    }
}
