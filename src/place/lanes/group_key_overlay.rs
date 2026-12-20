use super::*;

pub(super) fn group_key_overlay(moot: [u8; 32]) -> [u8; 32] {
    sync_overlay_topic(stickleback::group_key_sync_topic(
        stickleback::GroupSessionId(moot),
    ))
}
