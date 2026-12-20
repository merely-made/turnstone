use super::*;

impl PlaceMemberAccess {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pull => "pull only",
            Self::Read => "reader",
            Self::Write => "writer",
            Self::Manage => "manager",
        }
    }
}
