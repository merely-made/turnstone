use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacePrekeyOfferV1 {
    pub version: u16,
    pub moot: PlaceId,
    pub root: String,
    pub prekey: String,
}
