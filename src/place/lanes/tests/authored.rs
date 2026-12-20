use super::*;

pub(super) fn authored(
    updates: &std::sync::mpsc::Receiver<Update>,
    request: u64,
) -> Result<crate::place::OfflinePlaceSnapshot, String> {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if let Ok(Update::PlaceCommandDone {
            request: got,
            result,
            ..
        }) = updates.recv_timeout(Duration::from_secs(10))
            && got == request
        {
            return result;
        }
    }
    panic!("request {request} never answered");
}
