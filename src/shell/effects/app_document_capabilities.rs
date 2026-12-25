pub(in super::super) fn app_document_capabilities(
    capabilities: inker::DocumentCapabilities,
) -> crate::content::DocumentCapabilityFacts {
    use crate::content::{CapabilityStatus, DocumentCapabilityFacts};

    fn status(value: inker::DocumentCapabilityStatus) -> CapabilityStatus {
        match value {
            inker::DocumentCapabilityStatus::Supported => CapabilityStatus::Supported,
            inker::DocumentCapabilityStatus::Unsupported { reason } => {
                CapabilityStatus::Unsupported { reason }
            },
            inker::DocumentCapabilityStatus::Partial { detail } => {
                CapabilityStatus::Partial { detail }
            },
        }
    }

    DocumentCapabilityFacts {
        find_in_page: status(capabilities.find_in_page),
        page_zoom: status(capabilities.page_zoom),
        page_capture: status(capabilities.page_capture),
        navigation: status(capabilities.navigation),
        request_filter: CapabilityStatus::Supported,
    }
}

pub(in super::super) fn app_surface_capabilities(
    web: &dyn inker::WebSurface,
) -> crate::content::DocumentCapabilityFacts {
    use crate::content::{CapabilityStatus, DocumentCapabilityFacts};

    let request_filter = match web.capabilities().request_filter {
        inker::WebFeatureStatus::Supported => CapabilityStatus::Supported,
        inker::WebFeatureStatus::Partial { detail } => CapabilityStatus::Partial { detail },
        inker::WebFeatureStatus::Unsupported { reason } => CapabilityStatus::Unsupported { reason },
    };
    DocumentCapabilityFacts {
        request_filter,
        ..app_document_capabilities(web.document_capabilities())
    }
}
