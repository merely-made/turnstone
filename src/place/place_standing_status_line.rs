use super::*;

impl PlaceStanding {
    pub fn status_line(self) -> Option<String> {
        match self {
            Self::Member => None,
            Self::MembershipRevoked => Some("Membership: revoked".into()),
            Self::GrantRevoked => Some("Grant: revoked".into()),
            Self::GrantExpired { at_ms } => Some(format!("Grant: expired at {}", utc_ms(at_ms))),
        }
    }

    pub fn refusal(self) -> Option<String> {
        match self {
            Self::Member => None,
            Self::MembershipRevoked => Some("its place membership was revoked".into()),
            Self::GrantRevoked => Some("its grant was revoked".into()),
            Self::GrantExpired { at_ms } => Some(format!("its grant expired at {}", utc_ms(at_ms))),
        }
    }
}
