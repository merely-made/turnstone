use super::*;

pub fn found_place_group(
    directory: &Path,
    identity: &dyn crate::place::lanes::SeatSigner,
    moot: [u8; 32],
) -> Result<(), String> {
    prepare_group_identity(directory, identity, moot)?;
    let mut group = load_group_session(directory, identity, moot)?;
    let members = group
        .members()
        .map_err(|error| format!("read group membership: {error}"))?;
    if !members.is_empty() {
        return Ok(());
    }
    group
        .create(&[])
        .map_err(|error| format!("create place group: {error}"))?;
    save_group_session(directory, identity, &group)
}
