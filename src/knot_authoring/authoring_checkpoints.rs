// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Checkpoint admission for the normal endpoint-backed authoring tile.

use super::*;
use knot_document::{KnotDocumentCheckpointBaselineV1, KnotDocumentCheckpointSourceV1};

pub(super) struct AuthoringCheckpoints {
    path: PathBuf,
    hooks: Arc<dyn crate::knot_document_surface::DocumentCheckpointHooks>,
    pending: Option<String>,
    enrolled: bool,
    history_generation: Option<u64>,
}

impl AuthoringCheckpoints {
    pub(super) fn can_release(&self) -> bool {
        self.hooks.can_release_versions()
    }

    pub(super) fn local(hub: &KnotHub, address: &str, visiting: bool) -> Option<Self> {
        if visiting {
            return None;
        }
        let hooks = hub.checkpoint_hooks.lock().ok()?.clone()?;
        let path = url::Url::parse(address).ok()?.to_file_path().ok()?;
        Some(Self {
            path,
            hooks,
            pending: None,
            enrolled: false,
            history_generation: None,
        })
    }

    fn history_current(&self) -> bool {
        self.hooks.history_available()
            && self.history_generation == Some(self.hooks.history_generation())
    }
}

impl KnotDocumentSession {
    pub(crate) fn poll_checkpoint_clock(&mut self) -> bool {
        let Some(checkpoint) = &self.checkpoint else {
            return false;
        };
        let state = self.runner.state();
        if (state.opened_version.is_some() || state.kept_versions.is_some())
            && !checkpoint.history_current()
        {
            self.runner.update(|state| {
                state.opened_version = None;
                state.kept_comparison = None;
                state.kept_versions = None;
                state.checkpoint_status = Some("Version history is unavailable".into());
            });
            return true;
        }
        let previous = self.runner.state().checkpoint_status.clone();
        self.capture_periodic_if_due();
        self.refresh_checkpoint_status();
        self.runner.state().checkpoint_status != previous
    }

    fn capture_periodic_if_due(&mut self) {
        let dirty = self.runner.state().editor.is_dirty();
        if dirty
            && self
                .checkpoint
                .as_ref()
                .is_some_and(|checkpoint| checkpoint.hooks.periodic_due(&checkpoint.path))
        {
            self.keep_checkpoint("periodic");
        }
    }

    fn checkpoint_source(&self) -> Result<KnotDocumentCheckpointSourceV1, String> {
        let state = self.runner.state();
        let format = state
            .format
            .ok_or("This document has no native source format")?;
        let working = state.editor.source().as_bytes().to_vec();
        let saved = state.editor.saved_source().as_bytes();
        let baseline = if saved == working {
            KnotDocumentCheckpointBaselineV1::SameAsWorking
        } else {
            KnotDocumentCheckpointBaselineV1::Distinct(saved.to_vec())
        };
        let effects = self.hub.effect_checkpoints.as_ref().map_or_else(
            || missing_remote_effect(state),
            |index| index.snapshot(&self.address, &working),
        );
        Ok(KnotDocumentCheckpointSourceV1 {
            address: self.address.clone(),
            format,
            working,
            baseline,
            effects,
        })
    }

    pub(super) fn prepare_checkpoint_save(&mut self) -> Result<(), String> {
        if self.checkpoint.is_none() {
            return Ok(());
        }
        let source = self.checkpoint_source()?;
        let checkpoint = self.checkpoint.as_mut().expect("checkpoint configured");
        checkpoint.pending = Some(checkpoint.hooks.prepare_save(&checkpoint.path, source)?);
        Ok(())
    }

    pub(super) fn finish_checkpoint_save(&mut self, written: bool) {
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return;
        };
        let Some(ticket) = checkpoint.pending.take() else {
            return;
        };
        let status = checkpoint
            .hooks
            .finish_save(&ticket, written)
            .unwrap_or_else(|error| error);
        self.runner
            .update(|state| state.checkpoint_status = Some(status));
    }

    pub(super) fn observe_checkpoint_edit(&mut self) {
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return;
        };
        if checkpoint.enrolled || !self.runner.state().editor.is_dirty() {
            return;
        }
        match checkpoint.hooks.accepted_edit(&checkpoint.path) {
            Ok(()) => checkpoint.enrolled = true,
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }

    pub(super) fn keep_checkpoint(&mut self, reason: &str) {
        if self.checkpoint.is_none() {
            return;
        }
        let result = self.checkpoint_source().and_then(|source| {
            let checkpoint = self.checkpoint.as_ref().expect("checkpoint configured");
            checkpoint.hooks.keep(&checkpoint.path, source, reason)
        });
        let status = result.unwrap_or_else(|error| error);
        self.runner
            .update(|state| state.checkpoint_status = Some(status));
    }

    fn refresh_checkpoint_status(&mut self) {
        let Some(checkpoint) = &self.checkpoint else {
            return;
        };
        let current = self.runner.state().checkpoint_status.as_deref();
        if !matches!(current, Some("Keeping version" | "Saved, keeping version")) {
            return;
        }
        if let Some(status) = checkpoint.hooks.version_status(&checkpoint.path)
            && current != Some(status.as_str())
        {
            self.runner
                .update(|state| state.checkpoint_status = Some(status));
        }
    }

    pub(super) fn list_checkpoints(&mut self) {
        let Some(checkpoint) = &mut self.checkpoint else {
            return;
        };
        if !checkpoint.hooks.history_available() {
            self.runner.update(|state| {
                state.checkpoint_status = Some("Version history is unavailable".into());
            });
            return;
        }
        let generation = checkpoint.hooks.history_generation();
        match checkpoint.hooks.versions(&checkpoint.path) {
            Ok(versions)
                if checkpoint.hooks.history_available()
                    && checkpoint.hooks.history_generation() == generation =>
            {
                checkpoint.history_generation = Some(generation);
                self.runner.update(|state| {
                    state.opened_version = None;
                    state.kept_comparison = None;
                    state.kept_versions = Some(versions);
                });
            },
            Ok(_) => self.runner.update(|state| {
                state.checkpoint_status = Some("Version history is unavailable".into());
            }),
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }

    pub(super) fn open_checkpoint(&mut self, id: &str, label: String) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        match checkpoint.hooks.open_version(id) {
            Ok((source, context)) if checkpoint.history_current() => self.runner.update(|state| {
                state.opened_version = Some((id.to_owned(), label, source, context));
                state.kept_comparison = None;
            }),
            Ok(_) => self.runner.update(|state| {
                state.checkpoint_status = Some("Version history is unavailable".into());
            }),
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }

    pub(super) fn compare_checkpoint(&mut self, id: &str) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        if !self
            .runner
            .state()
            .opened_version
            .as_ref()
            .is_some_and(|(current, ..)| current == id)
        {
            return;
        }
        let comparison = self
            .checkpoint_source()
            .and_then(|source| {
                checkpoint
                    .hooks
                    .compare_version(id, &checkpoint.path, source)
            })
            .unwrap_or_else(|error| error);
        if checkpoint.history_current() {
            self.runner
                .update(|state| state.kept_comparison = Some(comparison));
        }
    }

    pub(super) fn release_checkpoint(&mut self, id: &str) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        match checkpoint.hooks.release_version(id) {
            Ok(()) => self.runner.update(|state| {
                state.opened_version = None;
                state.kept_comparison = None;
                state.kept_versions = None;
                state.checkpoint_status = Some("Version released".into());
            }),
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }
}

/// The wire preview is never a substitute for exact producer evidence. A
/// child or visiting endpoint may display a result without supplying it.
fn missing_remote_effect(state: &AuthoringState) -> knot_document::KnotCheckpointEffectsV1 {
    let mut effects = knot_document::KnotCheckpointEffectsV1::default();
    let Some(derived) = state.derived.as_ref().filter(|_| !state.editor.is_dirty()) else {
        return effects;
    };
    let mut summary = derived.summary.split_ascii_whitespace();
    let kind = summary.next();
    let count = summary
        .next()
        .and_then(|value| value.trim_end_matches(';').parse::<usize>().ok())
        .unwrap_or_default();
    if count > 0 {
        let unavailable = Err("This endpoint did not supply the exact effect record".into());
        match kind {
            Some("resolved") => effects.resolved = Some(unavailable),
            Some("ran") => effects.computed = Some(unavailable),
            _ => {},
        }
    }
    effects
}
