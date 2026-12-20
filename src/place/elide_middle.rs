use super::*;

pub fn elide_middle(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= ELIDE_HEAD + ELIDE_TAIL + 1 {
        return value.to_string();
    }
    let head: String = chars[..ELIDE_HEAD].iter().collect();
    let tail: String = chars[chars.len() - ELIDE_TAIL..].iter().collect();
    format!("{head}…{tail}")
}
