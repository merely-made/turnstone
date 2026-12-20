use super::*;

pub(super) fn random_id() -> Result<[u8; 32], String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| format!("draw place identifier: {error}"))?;
    Ok(bytes)
}
