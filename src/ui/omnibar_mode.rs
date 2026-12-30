use super::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OmnibarMode {
    #[default]
    Address,
    #[cfg(feature = "authoring")]
    ClipDestination { prompt: uuid::Uuid, labels: Vec<String> },
    CapturedPages,
    CatalogueSites {subject:Option<u8>},
    ReviewListings(crate::place::catalogue::ListingReview),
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
    GeminiLogin(GeminiLoginPrompt),
}
