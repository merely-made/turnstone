use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceCardV1 {
    pub version: u16,
    pub binding: PlaceBindingV1,
    pub founder_root: String,
    pub rendezvous: Vec<invite::RendezvousV1>,
}
