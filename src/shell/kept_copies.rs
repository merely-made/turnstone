// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Local document session for a kept copy (synthesis plan D57).
//!
//! The engine accepts only a canonical kept-copy address and a document the
//! shell already built from held text. It has no fetcher and cannot open the
//! page's own address.

use inker::{DocumentSession, EngineDocument, SessionEngine, SessionError, SessionSpawnRequest};
use netrender::Scene;

pub(crate) struct KeptCopySessionEngine;

impl SessionEngine<Scene> for KeptCopySessionEngine {
    fn engine_id(&self) -> &str {
        crate::kept_copies::ENGINE_ID
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        crate::kept_copies::parse_address(&request.address)
            .map_err(SessionError::SpawnFailed)?
            .ok_or_else(|| SessionError::SpawnFailed("the address is not a kept copy".into()))?;
        let body = request.body.as_deref().ok_or_else(|| {
            SessionError::Unsupported("a kept copy requires host-resolved text".into())
        })?;
        let document: EngineDocument = serde_json::from_str(body)
            .map_err(|error| SessionError::SpawnFailed(error.to_string()))?;
        if document.address != request.address
            || document.provenance.source_kind.as_deref() != Some(crate::kept_copies::ENGINE_ID)
            || document.provenance.canonical_uri.as_deref() != Some(request.address.as_str())
            || document.content_type != crate::kept_copies::CONTENT_TYPE
        {
            return Err(SessionError::SpawnFailed(
                "the kept copy's identity differs".into(),
            ));
        }
        let doc = mere_document_lanes::SmolwebDocument::from_document_with_theme(
            document,
            mere_document_lanes::SmolwebTheme::System,
        );
        Ok(Box::new(mere_document_lanes::SmolwebDocumentSession::new(
            doc,
            request.viewport,
        )))
    }
}

#[cfg(test)]
#[path = "kept_copies_tests.rs"]
mod tests;
