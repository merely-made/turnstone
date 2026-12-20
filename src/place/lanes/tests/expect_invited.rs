use super::*;

pub(super) fn expect_invited(
    updates: &std::sync::mpsc::Receiver<Update>,
    what: &str,
) -> Box<crate::place::invite::PlaceInviteV1> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        assert!(Instant::now() < deadline, "{what}: never answered");
        match updates.recv_timeout(Duration::from_secs(5)) {
            Ok(Update::PlaceInvited {
                result: Ok(invite), ..
            }) => return invite,
            Ok(Update::PlaceInvited {
                result: Err(error), ..
            }) => panic!("{what}: refused: {error}"),
            _ => continue,
        }
    }
}
