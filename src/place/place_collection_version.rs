use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceCollectionVersion {
    pub moot: PlaceId,
    pub collection: PlaceCollectionId,
    pub frontier: Vec<[u8; 32]>,
    pub membership_commitment: [u8; 32],
}
