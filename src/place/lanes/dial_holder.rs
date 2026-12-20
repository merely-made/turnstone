use super::*;

pub(crate) fn dial_holder(
    lanes: &LiveLanes,
    holder_ticket: &str,
    grant: &[u8],
    identity: &dyn PlaceIdentity,
    nonce: [u8; 32],
) -> Result<(PlaceProjectionCarrier, PeerID), String> {
    holder_dial(lanes, holder_ticket, grant, identity, nonce)?.open()
}
