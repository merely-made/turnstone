#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentCapabilitiesView {
    pub find_in_page: String,
    pub page_zoom: String,
    pub page_capture: String,
    pub navigation: String,
}
