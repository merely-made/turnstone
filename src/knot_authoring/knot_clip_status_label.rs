use super::*;

impl KnotClipStatus {
    pub(crate) const MISSING_CITATION: &'static str =
        "Passage saved. Citation not retained. Do not insert the clip again.";

    pub(crate) const UNCORRELATED: &'static str = "The expected passage is in the note. This call and its citation could not be confirmed. Do not insert again.";

    pub fn label(&self) -> String {
        match self {
            Self::Ready => "ready".into(),
            Self::Sending => "clipping".into(),
            Self::Saved => "clip saved".into(),
            Self::AppendPresent { .. } => Self::UNCORRELATED.into(),
            Self::SavedWithoutContinuity { .. } => {
                "Passage and citation saved. Earlier passage tracking failed.".into()
            },
            Self::SavedWithoutCitation { .. } => Self::MISSING_CITATION.into(),
            Self::Unconfirmed => {
                "Clip save unconfirmed. Check the note before trying again.".into()
            },
            Self::Stale => "clip target changed; retry".into(),
            Self::Rejected(reason) => reason.clone(),
        }
    }
}
