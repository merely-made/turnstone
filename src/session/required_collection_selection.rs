pub(super) fn required_collection_selection<'de, D>(
    deserializer: D,
) -> Result<Option<crate::place::PlaceCollectionVersion>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    serde::Deserialize::deserialize(deserializer)
}
