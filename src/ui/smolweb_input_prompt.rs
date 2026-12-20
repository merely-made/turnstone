use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmolwebInputPrompt {
    pub node: Uuid,
    pub requested_url: String,
    pub input_url: String,
    pub prompt: String,
    pub sensitive: bool,
}
