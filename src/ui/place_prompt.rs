#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacePrompt {
    FoundPlace,
    ExportCard,
    RefreshContact,
    OfferPrekey,
    Invite,
    InviteReader,
    Join,
    SendMessage,
    AdvertiseSite {subject:u8,expected_address:[u8;32],visibility:crate::place::catalogue::CatalogueVisibility},
}
