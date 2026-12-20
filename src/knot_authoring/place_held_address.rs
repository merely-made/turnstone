pub fn place_held_address(holder_root: &[u8; 32], path: &str) -> String {
    format!(
        "knot://{}/{}",
        crate::place::hex32(holder_root),
        path.trim_start_matches('/')
    )
}
