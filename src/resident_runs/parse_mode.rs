use super::*;

pub(super) fn parse_mode(s: &str) -> Result<Mode, String> {
    match s {
        "Read" => Ok(Mode::Read),
        "Write" => Ok(Mode::Write),
        "Delegate" => Ok(Mode::Delegate),
        _ => Err("invalid stored run mode".into()),
    }
}
