pub fn normalize_address(text: &str) -> Option<String> {
    if let Some(file) = crate::shell::practice_audio::normalize_recording_path(text) {
        return Some(file);
    }
    if crate::nomadnet::parse_address(text).is_some() {
        return Some(text.to_string());
    }
    if text.contains("://") {
        return Some(text.to_string());
    }
    let host_like =
        !text.contains(' ') && text.contains('.') && !text.starts_with('.') && !text.ends_with('.');
    host_like.then(|| format!("https://{text}"))
}
