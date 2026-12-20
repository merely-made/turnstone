use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct DocumentFindView {
    pub target: Uuid,
    pub query: String,
    pub caret: usize,
    pub selection: String,
    pub count: usize,
    pub current: Option<usize>,
    pub pending: bool,
    pub status: String,
    pub current_role: Option<String>,
    pub current_label: Option<String>,
}
