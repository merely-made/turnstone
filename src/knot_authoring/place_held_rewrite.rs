use super::*;

pub fn place_held_rewrite(
    address: &str,
    vault_root: &std::path::Path,
    holder_root: &[u8; 32],
) -> Option<String> {
    if parse_place_held_address(address).is_some() {
        return None;
    }
    if let Some(name) = address
        .get(..13)
        .filter(|prefix| prefix.eq_ignore_ascii_case("knot://vault/"))
        .and(address.get(13..))
        .map(|rest| rest.trim_start_matches('/'))
        .filter(|rest| !rest.is_empty())
    {
        return Some(place_held_address(holder_root, name));
    }
    let path = url::Url::parse(address).ok()?.to_file_path().ok()?;
    let relative = vault_relative(&path, vault_root)?;
    Some(place_held_address(holder_root, &relative))
}
