use super::*;

pub(super) fn effect_mode(name: &str) -> Result<String, String> {
    let value = std::env::var(name).unwrap_or_else(|_| "never".into());
    match value.as_str() {
        "auto" | "ask" | "never" => Ok(value),
        _ => Err(format!("{name} must be auto, ask, or never")),
    }
}
