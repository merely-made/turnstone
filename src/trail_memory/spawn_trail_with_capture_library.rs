use super::*;

pub(crate) fn spawn_trail_with_capture_library(
    wake: Wake,
    dir: PathBuf,
    capture_library: crate::place::captured_collection::LocalCaptureLibrary,
) -> (ActorHandle<TrailCommand>, Receiver<Update>) {
    spawn_trail_for_session(wake, Some(dir), capture_library, uuid::Uuid::nil())
}
