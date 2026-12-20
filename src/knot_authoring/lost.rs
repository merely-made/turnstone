use super::*;

pub(super) fn lost(visiting: bool, reason: String) -> HubEvent {
    if visiting {
        HubEvent::Unavailable(reason)
    } else {
        HubEvent::Revoked(reason)
    }
}
