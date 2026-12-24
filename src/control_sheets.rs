use control_tokens::control_tokens;
pub use control_tokens::{ControlSheet, ControlToken, ControlTokenKind};

include!("control_sheets/sheets.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_token_is_named_once_and_carries_the_turnstone_prefix() {
        let mut seen = std::collections::BTreeSet::new();
        for sheet in CONTROL_SHEETS {
            assert_eq!(sheet.prefix, TURNSTONE_PREFIX);
            for token in sheet.tokens {
                assert!(seen.insert(token.name), "{} is declared twice", token.name);
            }
        }
        assert_eq!(seen.len(), 242);
    }
}
