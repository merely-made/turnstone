use super::*;

pub(super) fn key(n: u128) -> ContentKey {
    ContentKey::Node(uuid::Uuid::from_u128(n))
}
