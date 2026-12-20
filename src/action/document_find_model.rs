use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocumentFindModel {
    pub count: usize,
    pub matches: Vec<DocumentFindMatch>,
    pub current: Option<usize>,
    pub complete: bool,
}
