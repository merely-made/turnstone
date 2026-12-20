use super::*;

pub fn world_cap() -> Cap {
    Cap::Scope(servitor::ScopePath::parse(SCENARIO_SCOPE).expect("a valid scope"))
}
