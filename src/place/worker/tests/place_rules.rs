use super::*;

pub(crate) fn place_rules(founder_id: [u8; 32], moot: [u8; 32]) -> ConstitutionRules {
    super::super::place_rules(founder_id, founder_id, moot, 10, Some(1_000))
}
