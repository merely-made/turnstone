use super::*;

pub(super) fn converge_until(
    worker: &armillary::ActorHandle<PlaceWorkerCommand>,
    updates: &std::sync::mpsc::Receiver<Update>,
    session: SessionId,
    what: &str,
    done: impl Fn(&crate::place::OfflinePlaceSnapshot) -> bool,
) -> crate::place::OfflinePlaceSnapshot {
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut last = None;
    worker.command(PlaceWorkerCommand::Resync {
        session,
        generation: 1,
    });
    loop {
        assert!(
            Instant::now() < deadline,
            "{what}: never happened; {last:?}"
        );
        match updates.recv_timeout(Duration::from_secs(10)) {
            Ok(Update::PlaceLanesAdvanced { .. }) => {
                worker.command(PlaceWorkerCommand::Resync {
                    session,
                    generation: 1,
                });
            },
            Ok(Update::PlaceOpened {
                result: Ok(snapshot),
                ..
            })
            | Ok(Update::PlaceCommandDone {
                result: Ok(snapshot),
                ..
            }) => {
                if done(&snapshot) {
                    return snapshot;
                }
                last = Some(snapshot);
                std::thread::sleep(Duration::from_millis(300));
                worker.command(PlaceWorkerCommand::Resync {
                    session,
                    generation: 1,
                });
            },
            Ok(Update::PlaceCommandDone {
                result: Err(error), ..
            }) => panic!("{what}: command refused: {error}"),
            _ => continue,
        }
    }
}
