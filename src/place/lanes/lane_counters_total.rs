use super::*;

impl LaneCounters {
    pub(super) fn total(&self) -> u64 {
        let lanes: u64 = self
            .handles
            .iter()
            .map(|handle| handle.lock().map(|status| status.ops_received).unwrap_or(0))
            .sum();
        let clock = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let clock = if self
            .catalogue_clock
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            clock
        } else {
            0
        };
        lanes
            + self.catalogue.status().received
            + clock
            + self
                .projection
                .as_ref()
                .map(ProjectionWatchCounters::total)
                .unwrap_or(0)
    }
}
