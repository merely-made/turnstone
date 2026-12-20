use super::*;

pub(super) fn viewing_profile() -> chirograph::CapabilityProfile {
    chirograph::CapabilityProfile::new([
        chirograph::PresentationCapability::EditableText,
        chirograph::PresentationCapability::PortableCard,
    ])
}
