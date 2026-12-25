use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OmnibarMode {
    #[default]
    Address,
    CapturedPages,
    CatalogueSites {subject:Option<u8>},
    Collections {
        question: crate::app::collections::Question,
        back_to: crate::surface::FocusTarget,
    },
    SavedSources,
    SmolwebInput(SmolwebInputPrompt),
    SmolwebSubmission(SmolwebSubmissionPrompt),
    MicronForm(MicronFormPrompt),
    SmolwebSubmissionResult(SmolwebSubmissionResult),
    GeminiIdentity(GeminiIdentityPrompt),
    GeminiTrust(GeminiTrustPrompt),
}
