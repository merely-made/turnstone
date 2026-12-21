pub fn normalize_address(text: &str) -> Option<String> {
    if let Some(file) = crate::shell::practice_audio::normalize_recording_path(text) {
        return Some(file);
    }
    crate::browser::normalize_address(text)
}
