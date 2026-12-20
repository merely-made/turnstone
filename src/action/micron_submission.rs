#[derive(Clone, PartialEq, Eq)]
pub struct MicronSubmission {
    pub target: String,
    pub values: std::collections::BTreeMap<String, String>,
}
