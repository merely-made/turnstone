use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmolwebSubmissionPrompt {
    pub source: Option<Uuid>,
    pub target: String,
    pub protocol: SmolwebSubmissionProtocol,
    pub stage: SmolwebSubmissionStage,
    pub body: Vec<u8>,
    pub file_name: Option<String>,
    pub mime: String,
    pub token: Option<crate::action::SensitiveString>,
}
