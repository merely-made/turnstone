use super::*;

pub(crate) fn root_grant_id(moot: [u8; 32]) -> [u8; 32] {
    place_tag(b"turnstone.place.root-grant.v1/", moot)
}
