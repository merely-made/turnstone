use super::*;

pub fn prepare_group_identity(
    directory: &Path,
    identity: &dyn crate::place::lanes::SeatSigner,
    moot: [u8; 32],
) -> Result<Vec<u8>, String> {
    let storage = sealed_group_store(directory, identity, moot)?;
    if let Some(bundle) = storage
        .load_record(GROUP_PREKEY_RECORD)
        .map_err(|error| format!("load sealed group pre-key: {error}"))?
    {
        return Ok(bundle);
    }
    let writer = identity.writer(moot)?;
    let (list, device) = identity.documents(&crate::place::lanes::transport_label(moot))?;
    let (session, inbox, bundle) = pollster::block_on(gemot::moot::directory::prepare_with_delivery(
        moot, &writer, list, device,
    )).map_err(|error| format!("create group session: {error}"))?;
    save_group_session(directory, identity, &session)?;
    storage
        .save_record(MACHINE_INBOX_RECORD, &inbox.to_bytes().map_err(|e| e.to_string())?)
        .map_err(|e| format!("seal private welcome inbox: {e}"))?;
    storage
        .save_record(GROUP_PREKEY_RECORD, &bundle)
        .map_err(|error| format!("seal group pre-key: {error}"))?;
    Ok(bundle)
}
