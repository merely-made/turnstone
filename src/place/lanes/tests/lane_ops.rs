use super::*;

pub(super) fn lane_ops(snapshot: &crate::place::OfflinePlaceSnapshot) -> Vec<(String, u64)> {
    snapshot
        .sync
        .as_ref()
        .expect("a live writer has lanes")
        .lanes
        .iter()
        .map(|lane| (lane.name.to_string(), lane.ops_received))
        .collect()
}
