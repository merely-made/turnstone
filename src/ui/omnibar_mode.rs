use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OmnibarMode {
    #[default]
    Address,
    CapturedPages,
    CatalogueSites {subject:Option<u8>},
    SavedSources,
    PlaceStatus,
    PackStatus,
    RenameSession(crate::panes::SessionId),
    Place(PlacePrompt),
    SmolwebInput(SmolwebInputPrompt),
    SmolwebSubmission(SmolwebSubmissionPrompt),
    MicronForm(MicronFormPrompt),
    SmolwebSubmissionResult(SmolwebSubmissionResult),
    GeminiIdentity(GeminiIdentityPrompt),
    GeminiTrust(GeminiTrustPrompt),
}
