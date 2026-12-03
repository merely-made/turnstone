// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::panes::{PaneSource, SerializedSource, SourceRef, SourceSchemaId};
use serde::Deserialize;

use super::SOURCE_SCHEMA;

#[derive(Deserialize, serde::Serialize)]
pub(super) struct ResidentSource {
    pub(super) domain: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) revision: Option<scenotime::EngineRevision>,
}

pub(crate) fn source(domain: &str) -> PaneSource {
    source_at(domain, None)
}

pub(crate) fn source_at(domain: &str, revision: Option<scenotime::EngineRevision>) -> PaneSource {
    let value = ResidentSource {
        domain: domain.into(),
        revision,
    };
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload: serde_json::to_value(value).expect("a resident graph source serializes"),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_pane_keeps_the_original_domain_only_source() {
        let original = serde_json::json!({ "domain": "notes" });
        let restored: ResidentSource = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(restored.domain, "notes");
        assert!(restored.revision.is_none());
        let PaneSource::Fixed(SourceRef::External { payload, .. }) = source(&restored.domain)
        else {
            panic!("resident graph sources are external");
        };
        assert_eq!(payload.version, 1);
        assert_eq!(payload.payload, original);
    }
}
