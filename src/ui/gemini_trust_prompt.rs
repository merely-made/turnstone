use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeminiTrustPrompt {
    pub node: Uuid,
    pub requested_url: String,
    pub fetch_url: String,
    pub target: String,
    pub pinned: String,
    pub seen: String,
}
