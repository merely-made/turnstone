pub fn parse_place_held_address(address: &str) -> Option<([u8; 32], String)> {
    let parsed = gemot_address::KnotAddress::parse(address).ok()?;
    Some((*parsed.log_key()?, parsed.path))
}
