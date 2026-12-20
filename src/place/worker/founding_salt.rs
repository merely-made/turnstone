use super::*;

pub(super) fn founding_salt(moot: [u8; 32]) -> Vec<u8> {
    let mut salt = Vec::with_capacity(61);
    salt.extend_from_slice(b"turnstone.place.founding.v1/");
    salt.extend_from_slice(&moot);
    salt
}
