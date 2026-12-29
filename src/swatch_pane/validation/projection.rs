use graphshell_host::pinned_shacl::{PinnedValidation, ValidationRevision};
use mere::acquire::page_claims::KeptPageClaims;

/// Keep each validator's own report and the page revision it actually read.
pub enum Projection {
    Shacl(Box<PinnedValidation>),
    ShEx {
        pin: Box<pandect::PinnedView<kernel::graph::Graph>>,
        revision: ValidationRevision,
        kept: Box<KeptPageClaims>,
        report: mere_shex::ValidationReport,
    },
}

impl Projection {
    #[cfg(test)]
    pub fn pin(&self) -> &pandect::PinnedView<kernel::graph::Graph> {
        match self {
            Self::Shacl(v) => v.pin(),
            Self::ShEx { pin, .. } => pin,
        }
    }

    pub fn revision(&self) -> &ValidationRevision {
        match self {
            Self::Shacl(v) => v.revision(),
            Self::ShEx { revision, .. } => revision,
        }
    }

    pub fn kept(&self) -> &KeptPageClaims {
        match self {
            Self::Shacl(v) => v.kept(),
            Self::ShEx { kept, .. } => kept,
        }
    }

    #[cfg(test)]
    pub fn inference(&self) -> Option<(&mere::dataset::IndexedDataset, mere::dataset::DerivedKey)> {
        match self {
            Self::Shacl(v) => v.inference(),
            Self::ShEx { .. } => None,
        }
    }
}
