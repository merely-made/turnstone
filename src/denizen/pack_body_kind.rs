use super::*;

impl PackBody {
    pub fn kind(&self) -> crate::denizen::denizen_facets::DenizenKind {
        match self {
            PackBody::Scenario(_) => crate::denizen::denizen_facets::DenizenKind::Scenario,
            PackBody::Component(_) => crate::denizen::denizen_facets::DenizenKind::Pack,
        }
    }

    pub fn noun(&self) -> &'static str {
        match self {
            PackBody::Scenario(_) => "lua",
            PackBody::Component(_) => "wasm",
        }
    }
}
