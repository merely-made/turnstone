use super::*;

pub fn prepare_group_identity(
    directory: &Path,
    identity: &dyn IdentityProvider,
    moot: [u8; 32],
) -> Result<Vec<u8>, String> {
    let storage = sealed_group_store(directory, identity, moot)?;
    if let Some(bundle) = storage
        .load_record(GROUP_PREKEY_RECORD)
        .map_err(|error| format!("load sealed group pre-key: {error}"))?
    {
        return Ok(bundle);
    }
    let (session, prekey) = GroupSession::new(GroupSessionId(moot), identity)
        .map_err(|error| format!("create group session: {error}"))?;
    let bundle = prekey
        .to_bytes()
        .map_err(|error| format!("encode group pre-key: {error}"))?;
    save_group_session(directory, identity, &session)?;
    storage
        .save_record(GROUP_PREKEY_RECORD, &bundle)
        .map_err(|error| format!("seal group pre-key: {error}"))?;
    Ok(bundle)
}
