use super::*;

pub(super) fn next_nudge(founder: &ServedFounder, budget: Duration) -> Option<Duration> {
    let started = Instant::now();
    let deadline = started + budget;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        match founder.updates.recv_timeout(left) {
            Ok(Update::PlaceLanesAdvanced { .. }) => return Some(started.elapsed()),
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
}
