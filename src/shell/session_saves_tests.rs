use super::*;
use crate::session_persistence::SessionPersistence;
use kernel::graph::Graph;
use std::sync::Arc;

fn save_of(directory: &Path) -> SessionSave {
    let session = SessionPersistence::writable(directory.into(), None).unwrap();
    SessionSave::graph(&session, directory.into(), Arc::new(Graph::new())).unwrap()
}

fn quiet() -> Wake {
    Arc::new(|| {})
}

#[test]
fn each_wanted_save_waits_once_and_they_run_one_at_a_time_in_order() {
    let root = tempfile::tempdir().unwrap();
    let now = Instant::now();
    let mut saves = SessionSaves::default();
    let scene = Save::Scene(GraphId::new());
    for save in [Save::Session, scene, Save::Session, scene] {
        saves.want(save);
    }
    assert_eq!(saves.next(now), Some(Save::Session));
    saves.start(Save::Session, save_of(root.path()), quiet());
    saves.want(Save::Session);
    assert_eq!(saves.next(now), None);
    assert!(saves.wait().unwrap().written.is_ok());
    assert_eq!(saves.next(now), Some(scene));
    assert_eq!(saves.next(now), Some(Save::Session));
    assert_eq!(saves.next(now), None);
}

#[test]
fn a_rest_holds_back_what_waits_and_says_when_it_ends() {
    let now = Instant::now();
    let until = now + Duration::from_secs(1);
    let mut saves = SessionSaves::default();
    saves.rest(until);
    assert_eq!(saves.deadline(), None);
    saves.want(Save::Session);
    assert_eq!(saves.deadline(), Some(until));
    assert_eq!(saves.next(now), None);
    assert_eq!(saves.next(until), Some(Save::Session));
}

#[test]
fn a_finished_save_reports_what_it_wrote_and_wakes_the_window() {
    let root = tempfile::tempdir().unwrap();
    let (woken, wakes) = std::sync::mpsc::channel();
    let wake: Wake = Arc::new(move || woken.send(()).unwrap());
    let mut saves = SessionSaves::default();
    assert!(saves.take().is_none());
    saves.start(Save::Session, save_of(root.path()), wake);
    wakes.recv_timeout(Duration::from_secs(20)).unwrap();
    let finished = saves.take().unwrap();
    assert_eq!(finished.save, Save::Session);
    assert_eq!(finished.directory, root.path());
    assert!(finished.written.unwrap().is_empty());
    assert!(root.path().join("graph.json").is_file());
    assert!(saves.take().is_none());
}
