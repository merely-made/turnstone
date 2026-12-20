use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct FocusedNode {
    pub member: Uuid,
    pub url: String,
    pub caption: String,
    pub kept: bool,
    pub page_zoom_percent: u32,
    pub applied_page_zoom_percent: Option<u32>,
}
