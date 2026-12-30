use super::*;

impl KnotClipStatus {
    pub(crate) const MISSING_CITATION: &'static str =
        "Passage saved. Citation not retained. Do not insert the clip again.";

    pub fn label(&self) -> String {
        match self {
            Self::Ready => "ready".into(),
            Self::Sending => "clipping".into(),
            Self::Saved => "clip saved".into(),
            Self::SavedWithoutCitation { .. } => Self::MISSING_CITATION.into(),
            Self::Unconfirmed => {
                "Clip save unconfirmed. Check the note before trying again.".into()
            },
            Self::Stale => "clip target changed; retry".into(),
            Self::Rejected(reason) => reason.clone(),
        }
    }
}
