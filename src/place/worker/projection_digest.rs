use super::*;

pub(super) fn projection_digest<T: serde::Serialize>(domain: &[u8], value: &T) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain);
    hasher.update(&serde_json::to_vec(value).unwrap_or_default());
    hasher.finalize().to_hex().to_string()
}
