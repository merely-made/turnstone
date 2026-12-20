use super::*;

pub(super) fn visit_liveness_budget() -> Duration {
    env_integer("TURNSTONE_KNOT_VISIT_LIVENESS_MS", 0u64)
        .ok()
        .filter(|ms| *ms > 0)
        .map(Duration::from_millis)
        .unwrap_or(VISIT_LIVENESS_BUDGET)
}
