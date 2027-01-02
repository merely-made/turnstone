use std::time::{Duration, Instant};

pub(crate) const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(crate) struct SaveTimer {
    changed: Option<Instant>,
}

impl SaveTimer {
    pub(crate) fn changed(&mut self, now: Instant) {
        self.changed = Some(now);
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.changed.map(|changed| changed + SETTLE)
    }

    pub(crate) fn due(&self, now: Instant) -> bool {
        self.deadline().is_some_and(|deadline| now >= deadline)
    }

    pub(crate) fn pending(&self) -> bool {
        self.changed.is_some()
    }

    pub(crate) fn saved(&mut self) {
        self.changed = None;
    }
}
