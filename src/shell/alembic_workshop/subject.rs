use super::*;

pub(super) fn subject(owner: &Owner) -> [u8; 32] {
    *blake3::hash(format!("turnstone-public-example-helper-v1/{owner:?}").as_bytes()).as_bytes()
}
