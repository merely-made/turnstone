use super::*;

pub fn spawn_trail(wake: Wake, dir: PathBuf) -> (ActorHandle<TrailCommand>, Receiver<Update>) {
    spawn_trail_with_capture_library(
        wake,
        dir,
        crate::place::captured_collection::LocalCaptureLibrary::default(),
    )
}
