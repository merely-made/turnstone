use super::*;

pub fn hex32(bytes: &[u8; 32]) -> String {
    encode_hex(bytes)
}
