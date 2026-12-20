use super::*;

pub(super) fn reopen_cached_place(
    directory: &Path,
    binding: &PlaceBindingV1,
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
    settings: &PlaceWorkerSettings,
) -> Result<(OpenPlace, OfflinePlaceSnapshot), String> {
    let deadline = std::time::Instant::now() + RECONNECT_REOPEN_BUDGET;
    loop {
        match open_cached_place(directory, binding, identity, settings) {
            Err(error)
                if error.contains("already open") && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(25));
            },
            outcome => return outcome,
        }
    }
}
