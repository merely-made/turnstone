use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    Keep(SourceCaptureTarget),
    Validate(KeptSource),
    ValidateShEx(KeptSource),
    ChangeRecursion(KeptSource, mere_shacl::Recursion),
    ValidateWithPack(KeptSource),
    ValidateWithSchema(KeptSource, Vec<KeptSource>, bool),
    Reopen(KeptSource),
    Recheck(KeptSource, Uuid),
    Retry(KeptSource, crate::trail_memory::kept_validation::Retry),
    SelectRevision(KeptSource, Uuid),
    FollowLive(KeptSource),
    OpenEvidence(EvidenceTarget),
    CheckSignature(crate::kept_signature::Target, crate::kept_signature::Choice),
}

impl Intent {
    pub(crate) fn into_action(self, pane: crate::panes::PaneId) -> crate::action::Action {
        use crate::action::Action;
        match self {
            Self::Keep(target) => Action::CaptureSourceDocument { target },
            Self::Validate(source) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::Choose,
            },
            Self::ValidateShEx(source) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::ChooseShEx,
            },
            Self::ChangeRecursion(source, mode) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::Recursion(mode),
            },
            Self::ValidateWithPack(source) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::ChoosePack,
            },
            Self::ValidateWithSchema(source, kept, files) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::ChoosePackWithSchema { kept, files },
            },
            Self::Recheck(source, id) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::Recheck(id),
            },
            Self::Retry(source, retry) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::Retry(retry),
            },
            Self::Reopen(source) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::Reopen,
            },
            Self::SelectRevision(source, id) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::SelectRevision(id),
            },
            Self::FollowLive(source) => Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::FollowLive,
            },
            Self::OpenEvidence(target) => Action::RevealValidationEvidence { pane, target },
            Self::CheckSignature(target, choice) => Action::CheckKeptSignature {
                pane,
                target,
                choice,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shapes {
    Choose,
    ChooseShEx,
    ShEx {
        schema: std::path::PathBuf,
        map: std::path::PathBuf,
    },
    Recursion(mere_shacl::Recursion),
    ChoosePack,
    ChoosePackWithSchema {
        kept: Vec<KeptSource>,
        files: bool,
    },
    File(std::path::PathBuf),
    Pack(std::path::PathBuf),
    PackWithSchema {
        path: std::path::PathBuf,
        files: Vec<std::path::PathBuf>,
        kept: Vec<KeptSchema>,
    },
    Reopen,
    SelectRevision(Uuid),
    Recheck(Uuid),
    Retry(crate::trail_memory::kept_validation::Retry),
    FollowLive,
}

impl Shapes {
    pub(crate) fn changes_shapes(&self) -> bool {
        matches!(
            self,
            Self::Choose
                | Self::ChooseShEx
                | Self::ShEx { .. }
                | Self::Recursion(_)
                | Self::ChoosePack
                | Self::ChoosePackWithSchema { .. }
                | Self::File(_)
                | Self::Pack(_)
                | Self::PackWithSchema { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KeptSchema {
    pub source: KeptSource,
    pub capture: crate::source_capture::CaptureRequest,
    pub stored: crate::action::StoredSourceDocument,
}
