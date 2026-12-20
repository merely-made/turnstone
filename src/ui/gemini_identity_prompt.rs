use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeminiIdentityPrompt {
    pub node: Uuid,
    pub requested_url: String,
    pub identity_url: String,
    pub prompt: String,
}
