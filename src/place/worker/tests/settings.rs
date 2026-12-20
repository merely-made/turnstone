use super::*;

pub(crate) fn settings() -> PlaceWorkerSettings {
    open_file_room();
    PlaceWorkerSettings {
        authority_clock: AuthorityClock::Fixed(AUTHORITY_AT_MS),
        ..PlaceWorkerSettings::default()
    }
}
