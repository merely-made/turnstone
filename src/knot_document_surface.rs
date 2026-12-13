// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Turnstone admission for the reusable Knot document surface.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cambium::{DomHandle, GenetAppRunner, RetainedSurfaceSession, RunnerSurfaceSession};
pub use knot_document::DocumentCheckpointHooks;
use knot_document::{
    DocumentFormat, KNOT_DOCUMENT_CSS, KnotDocumentSession, KnotDocumentSurfaceState,
    knot_document_descriptor, knot_document_view_with_highlighting,
};
use mere_surface_api::{SurfaceAvailability, SurfaceDescriptor, SurfaceUnavailableReason};
use serde::{Deserialize, Serialize};

use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SerializedSource, SourceRef, SourceSchemaId};

pub const PANE_KIND: &str = "turnstone.knot-document";
pub const SOURCE_SCHEMA: &str = "knot.document.v1";
pub const SOURCE_VERSION: u32 = 1;

/// The durable source payload for a local Knot document pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KnotDocumentAccessV1 {
    #[default]
    ReadWrite,
    ReadOnly,
}

/// The durable source payload for a local Knot document pane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnotDocumentFileSourceV1 {
    pub path: PathBuf,
    #[serde(default)]
    pub access: KnotDocumentAccessV1,
}

pub fn file_source(path: impl Into<PathBuf>) -> PaneSource {
    file_source_with_access(path, KnotDocumentAccessV1::ReadWrite)
}

pub fn read_only_file_source(path: impl Into<PathBuf>) -> PaneSource {
    file_source_with_access(path, KnotDocumentAccessV1::ReadOnly)
}

fn file_source_with_access(path: impl Into<PathBuf>, access: KnotDocumentAccessV1) -> PaneSource {
    let payload = KnotDocumentFileSourceV1 {
        path: path.into(),
        access,
    };
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: SOURCE_VERSION,
            payload: serde_json::to_value(payload)
                .expect("a path-only Knot document source is serializable"),
        },
    })
}

/// The product-neutral registry adapter for one local Knot document.
pub struct KnotDocumentProvider {
    pane_kind: PaneKindId,
    source_schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    checkpoint_hooks: Option<Arc<dyn DocumentCheckpointHooks>>,
}

impl Default for KnotDocumentProvider {
    fn default() -> Self {
        Self {
            pane_kind: PaneKindId::new(PANE_KIND),
            source_schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: knot_document_descriptor(),
            checkpoint_hooks: None,
        }
    }
}

impl KnotDocumentProvider {
    pub fn with_checkpoint_hooks(mut self, hooks: Arc<dyn DocumentCheckpointHooks>) -> Self {
        self.checkpoint_hooks = Some(hooks);
        self
    }
}

impl SurfaceProvider for KnotDocumentProvider {
    fn pane_kind(&self) -> &PaneKindId {
        &self.pane_kind
    }

    fn source_schema(&self) -> &SourceSchemaId {
        &self.source_schema
    }

    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn stylesheet(&self) -> &str {
        KNOT_DOCUMENT_CSS
    }

    fn admit(
        &self,
        source: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        let PaneSource::Fixed(SourceRef::External { schema, payload }) = source else {
            return Err(SurfaceAdmissionError::InvalidSource {
                expected: self.source_schema.clone(),
                actual: None,
            });
        };
        if schema != &self.source_schema {
            return Err(SurfaceAdmissionError::InvalidSource {
                expected: self.source_schema.clone(),
                actual: Some(schema.clone()),
            });
        }
        if payload.version != SOURCE_VERSION {
            return Err(invalid_payload(format!(
                "version {} is not supported; expected {SOURCE_VERSION}",
                payload.version
            )));
        }
        let source: KnotDocumentFileSourceV1 = serde_json::from_value(payload.payload.clone())
            .map_err(|error| invalid_payload(error.to_string()))?;
        admit_file(&source.path)?;
        let mut state = KnotDocumentSurfaceState::new(open_session(&source)?);
        if let Some(hooks) = &self.checkpoint_hooks {
            state = state.with_checkpoint_hooks(hooks.clone());
        }
        let runner = GenetAppRunner::new(
            dom,
            |state| knot_document_view_with_highlighting(state, true),
            state,
        );
        let session = RunnerSurfaceSession::new(
            self.descriptor.clone(),
            runner,
            |_| SurfaceAvailability::Available,
            |_, _| {},
            |()| Vec::new(),
        )
        .with_poll(
            KnotDocumentSurfaceState::checkpoint_poll_due,
            KnotDocumentSurfaceState::poll_checkpoints,
        );
        Ok(Box::new(session))
    }
}

fn open_session(
    source: &KnotDocumentFileSourceV1,
) -> Result<KnotDocumentSession, SurfaceAdmissionError> {
    let result = match source.access {
        KnotDocumentAccessV1::ReadWrite => KnotDocumentSession::open(&source.path),
        KnotDocumentAccessV1::ReadOnly => KnotDocumentSession::open_read_only(&source.path),
    };
    result.map_err(|message| SurfaceAdmissionError::Unavailable {
        reason: SurfaceUnavailableReason::Other(message),
    })
}

fn invalid_payload(message: String) -> SurfaceAdmissionError {
    SurfaceAdmissionError::InvalidPayload {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        message,
    }
}

fn admit_file(path: &Path) -> Result<(), SurfaceAdmissionError> {
    if knot_document::is_retired_knot_path(path) {
        return Err(SurfaceAdmissionError::Unavailable {
            reason: SurfaceUnavailableReason::Other(knot_document::RETIRED_KNOT_FORMAT.into()),
        });
    }
    if !matches!(
        DocumentFormat::from_path(path),
        Some(
            DocumentFormat::Djot
                | DocumentFormat::Markdown
                | DocumentFormat::Scroll
                | DocumentFormat::Gemtext
                | DocumentFormat::Micron
        )
    ) {
        return Err(SurfaceAdmissionError::Unavailable {
            reason: SurfaceUnavailableReason::Unsupported,
        });
    }
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(SurfaceAdmissionError::Unavailable {
            reason: SurfaceUnavailableReason::Unsupported,
        }),
        Err(error) => Err(SurfaceAdmissionError::Unavailable {
            reason: match error.kind() {
                io::ErrorKind::NotFound => SurfaceUnavailableReason::Absent,
                io::ErrorKind::PermissionDenied => SurfaceUnavailableReason::Denied,
                _ => SurfaceUnavailableReason::Other(error.to_string()),
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contributed_surface::SurfaceProviderRegistry;
    use accesskit::{Action, Role};
    use tempfile::tempdir;

    #[test]
    fn registry_admits_the_published_knot_surface_from_a_versioned_file_source() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("field.djot");
        std::fs::write(&path, "# Field\n").unwrap();
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(KnotDocumentProvider::default())
            .expect("Knot provider");

        let pane = registry
            .admit(&PaneKindId::new(PANE_KIND), &file_source(&path))
            .expect("Knot document admission");
        assert_eq!(pane.descriptor(), &knot_document_descriptor());
        assert!(pane.availability().is_available());
    }

    #[test]
    fn absent_file_is_a_generic_typed_unavailable_surface() {
        let temp = tempdir().unwrap();
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(KnotDocumentProvider::default())
            .expect("Knot provider");

        let pane = registry
            .admit(
                &PaneKindId::new(PANE_KIND),
                &file_source(temp.path().join("missing.djot")),
            )
            .expect("generic unavailable surface");
        assert_eq!(
            pane.availability(),
            mere_surface_api::SurfaceAvailability::Unavailable(SurfaceUnavailableReason::Absent)
        );
    }

    #[test]
    fn read_only_source_opens_a_read_only_document_session() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("field.djot");
        std::fs::write(&path, "# Field\n").unwrap();
        let source = KnotDocumentFileSourceV1 {
            path,
            access: KnotDocumentAccessV1::ReadOnly,
        };

        let session = open_session(&source).expect("read-only session");
        assert_eq!(
            session.snapshot().write_posture,
            knot_document::KnotDocumentWritePostureV1::ReadOnly
        );
    }

    #[test]
    fn native_protocol_sources_are_admitted_by_extension() {
        let temp = tempdir().unwrap();
        let scroll = temp.path().join("reading.scroll");
        let gemtext = temp.path().join("capsule.gmi");
        let micron = temp.path().join("node.mu");
        std::fs::write(&scroll, "# Reading\n").unwrap();
        std::fs::write(&gemtext, "# Capsule\n").unwrap();
        std::fs::write(&micron, "Micron source: café and 東京.\n").unwrap();
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(KnotDocumentProvider::default())
            .expect("Knot provider");

        for path in [&scroll, &gemtext, &micron] {
            let pane = registry
                .admit(&PaneKindId::new(PANE_KIND), &file_source(path))
                .expect("native protocol source admission");
            assert!(pane.availability().is_available());
        }
    }

    #[test]
    fn native_protocol_file_sessions_edit_and_save_exact_source_bytes() {
        let temp = tempdir().unwrap();
        for (name, source) in [
            (
                "reading.scroll",
                "# Scroll\r\n=> /about About [Citation]\r\n",
            ),
            ("capsule.gmi", "# Gemini\r\n=> /about About\r\n"),
            ("node.mu", "Micron source: café and 東京.\r\n"),
        ] {
            let path = temp.path().join(name);
            std::fs::write(&path, source).unwrap();
            let mut session = open_session(&KnotDocumentFileSourceV1 {
                path: path.clone(),
                access: KnotDocumentAccessV1::ReadWrite,
            })
            .expect("editable native protocol session");
            session
                .apply(knot_document::KnotDocumentIntentV1::Edit(
                    cambium::TextCommand::SelectAll,
                ))
                .unwrap();
            let edited = format!("{source}\r\nNative source remains exact.\r\n");
            session
                .apply(knot_document::KnotDocumentIntentV1::Edit(
                    cambium::TextCommand::Insert(edited.clone()),
                ))
                .unwrap();
            let saved = session
                .apply(knot_document::KnotDocumentIntentV1::Save)
                .expect("native source save");
            assert!(!saved.dirty);
            assert_eq!(saved.text, edited);
            assert_eq!(std::fs::read(&path).unwrap(), edited.as_bytes());
        }
    }

    #[test]
    fn payload_version_is_checked_before_file_authority_is_opened() {
        let mut source = file_source("field.djot");
        let PaneSource::Fixed(SourceRef::External { payload, .. }) = &mut source else {
            unreachable!()
        };
        payload.version = SOURCE_VERSION + 1;
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(KnotDocumentProvider::default())
            .expect("Knot provider");

        assert!(matches!(
            registry.admit(&PaneKindId::new(PANE_KIND), &source),
            Err(SurfaceAdmissionError::InvalidPayload { .. })
        ));
    }

    #[test]
    fn retained_accessibility_distinguishes_editable_and_read_only_documents() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("field.djot");
        std::fs::write(&path, "# Field\n").unwrap();
        let mut registry = SurfaceProviderRegistry::new();
        registry
            .register_provider(KnotDocumentProvider::default())
            .expect("Knot provider");

        let mut editable = registry
            .admit(&PaneKindId::new(PANE_KIND), &file_source(&path))
            .expect("editable Knot surface");
        let _ = editable.scene(480, 320, 1.0);
        let (editable_tree, _) = editable.accessibility_tree().expect("editable projection");
        let editor = editable_tree
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == Role::TextInput && node.label() == Some("Document text"))
            .expect("editable text box");
        assert_eq!(editor.label(), Some("Document text"));
        assert!(editor.supports_action(Action::Click));
        assert!(editor.supports_action(Action::Focus));

        let mut read_only = registry
            .admit(&PaneKindId::new(PANE_KIND), &read_only_file_source(&path))
            .expect("read-only Knot surface");
        let _ = read_only.scene(480, 320, 1.0);
        let (read_only_tree, _) = read_only
            .accessibility_tree()
            .expect("read-only projection");
        let document = read_only_tree
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == Role::Document)
            .expect("read-only document semantics");
        assert_eq!(document.label(), Some("Read-only document text"));
        assert!(document.is_read_only());
        assert!(!document.supports_action(Action::Click));
    }
}
