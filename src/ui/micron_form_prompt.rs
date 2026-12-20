use super::*;

#[derive(Clone, PartialEq, Eq)]
pub struct MicronFormPrompt {
    pub source: Uuid,
    pub source_url: String,
    pub source_body: String,
    pub form: nematic::micron::forms::FormState,
    pub action: usize,
    pub resolved_target: Option<String>,
    pub stage: MicronFormStage,
    pub error: Option<String>,
}
