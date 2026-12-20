use super::*;

pub(super) fn cert_nonce(subject_hex: &str, cap: &Cap, generation: u64) -> [u8; 32] {
    *blake3::hash(format!("{subject_hex}/{generation}/{}", cap.to_wire()).as_bytes()).as_bytes()
}
