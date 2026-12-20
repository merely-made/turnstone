use super::*;

impl AuthorityClock {
    pub(crate) fn now_ms(self) -> u64 {
        match self {
            Self::SystemTime => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_millis() as u64),
            Self::Fixed(at_ms) => at_ms,
        }
    }
}
