use super::*;

pub(super) fn keyring_state(session: &GroupSession) -> Result<Vec<u8>, String> {
    session
        .data_keyring_state()
        .map_err(|error| format!("read group data epochs: {error}"))
}
