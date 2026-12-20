use super::*;

pub(super) fn settle(founder: &ServedFounder, quiet: Duration) -> usize {
    let mut seen = 0usize;
    while founder.updates.recv_timeout(quiet).is_ok() {
        seen += 1;
    }
    seen
}
