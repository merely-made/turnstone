#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueSiteDraft {
    pub visibility: CatalogueVisibility,
    pub address: String,
    pub title: String,
    pub abstract_text: String,
    pub scroll_subject: Option<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredSite {
    pub visibility: CatalogueVisibility,
    pub digest: [u8; 32],
    pub provider: [u8; 32],
    pub collection: [u8; 32],
    pub sequence: u64,
    pub address: String,
    pub title: String,
    pub abstract_text: String,
    pub scroll_subject: Option<u8>,
    pub expires_at_ms: u64,
}
pub fn subject_name(class: u8) -> &'static str {
    match class {
        0 => "General knowledge",
        1 => "Philosophy",
        2 => "Religion",
        3 => "Social sciences",
        4 => "Unclassified",
        5 => "Natural sciences",
        6 => "Applied sciences",
        7 => "Arts",
        8 => "Literature",
        9 => "History and geography",
        _ => "Unknown",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListingChoice {
    pub address_hash: [u8; 32],
    pub revision: [u8; 32],
    pub keep: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListingReview {
    pub address: String,
    pub options: Vec<(ListingChoice, Option<(String, u64)>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogueAction {
    BeginProtectedSite {
        subject: u8,
    },
    BeginAdvertiseSite {
        subject: u8,
    },
    CommitSiteAdvertisement {
        visibility: CatalogueVisibility,
        expected_address: [u8; 32],
        subject: u8,
        abstract_text: String,
    },
    BrowseSites {
        subject: Option<u8>,
    },
    OpenDiscoveredSite {
        digest: [u8; 32],
    },
    WithdrawSite {
        collection: [u8; 32],
    },
    ReviewListings { digest: [u8; 32] },
    KeepListing(ListingChoice),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogueVisibility {
    Public,
    Members,
}
impl CatalogueVisibility {
    pub fn label(self) -> &'static str {
        match self {
            Self::Public => "Public",
            Self::Members => "Members",
        }
    }
}
