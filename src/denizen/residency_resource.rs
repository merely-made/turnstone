pub fn residency_resource(subject_hex: &str) -> Vec<u8> {
    format!("denizen:{subject_hex}").into_bytes()
}
