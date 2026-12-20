use super::*;

pub fn spawn_pending_place_worker(
    wake: Wake,
    settings: PlaceWorkerSettings,
) -> (ActorHandle<PlaceWorkerCommand>, Receiver<Update>) {
    spawn_place_worker_with(wake, None, settings)
}
