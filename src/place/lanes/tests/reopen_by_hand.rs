use super::*;

pub(super) fn reopen_by_hand(
    directory: &Path,
    binding: &PlaceBindingV1,
    identity: &Arc<InMemoryProvider>,
) -> crate::place::worker::OpenPlace {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match open_cached_place(directory, binding, &shared(identity), &settings()) {
            Ok((open, _)) => return open,
            Err(error) if error.contains("already open") && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            },
            Err(error) => panic!("reopen {}: {error}", directory.display()),
        }
    }
}
