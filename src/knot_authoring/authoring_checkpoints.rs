use super::*;
use knot_document::DocumentCheckpointHooks;
use knot_document::{KnotDocumentCheckpointBaselineV1, KnotDocumentCheckpointSourceV1};

#[path = "checkpoint_history.rs"]
mod checkpoint_history;

pub(super) struct AuthoringCheckpoints {
    path: PathBuf,
    pub(super) hooks: Arc<crate::document_versions::Bridge>,
    pending: Option<(String, Option<Vec<u8>>)>,
    facet_acks: std::collections::VecDeque<(String, Option<Vec<u8>>)>,
    enrolled: bool,
    relation: Option<crate::document_versions::relations::Choice>,
    history_generation: Option<u64>,
    #[cfg(feature = "peers")]
    pub(super) group: group_requests::GroupRequests,
}

impl AuthoringCheckpoints {
    pub(super) fn initialize(&self, editor: &mut KnotEditor) -> Result<(), String> {
        self.hooks
            .vault_opened(&self.path, editor.saved_source().as_bytes())?;
        editor.initialize_saved_facets(self.hooks.initial_draft_facets(&self.path)?)
    }

    pub(super) fn can_release(&self) -> bool {
        self.hooks.can_release_versions()
    }

    pub(super) fn local(hub: &KnotHub, address: &str, visiting: bool) -> Option<Self> {
        if visiting {
            return None;
        }
        let hooks = hub.checkpoint_hooks.lock().ok()?.clone()?;
        let path = crate::document_versions::vault::place(address)
            .or_else(|| url::Url::parse(address).ok()?.to_file_path().ok())?;
        Some(Self {
            path,
            hooks,
            pending: None,
            facet_acks: Default::default(),
            enrolled: false,
            relation: None,
            history_generation: None,
            #[cfg(feature = "peers")]
            group: Default::default(),
        })
    }

    fn history_current(&self) -> bool {
        self.hooks.history_available()
            && self.history_generation == Some(self.hooks.history_generation())
    }
}

impl KnotDocumentSession {
    pub(super) fn review_wake(&self) -> Wake {
        self.hub.review_wake.clone()
    }
    fn acknowledge_facets(&mut self) -> bool {
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return false;
        };
        let mut changed = false;
        while let Some((ticket, _)) = checkpoint.facet_acks.front() {
            let Some(saved) = checkpoint.hooks.saved_draft_facets(ticket) else {
                break;
            };
            let (_, submitted) = checkpoint.facet_acks.pop_front().unwrap();
            if saved {
                self.runner
                    .update(|state| state.editor.accept_saved_facets(submitted));
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn poll_checkpoint_clock(&mut self) -> bool {
        let offered = self.poll_offered_selection();
        let reviewed = self.poll_review() || offered;
        #[cfg(feature = "peers")]
        let reviewed = self.poll_group_version() || reviewed;
        let acknowledged = self.acknowledge_facets() || reviewed;
        let Some(checkpoint) = &self.checkpoint else {
            return acknowledged;
        };
        let state = self.runner.state();
        if (state.opened_version.is_some() || state.kept_versions.is_some())
            && !checkpoint.history_current()
        {
            self.runner.update(|state| {
                state.opened_version = None;
                state.review = Default::default();
                state.kept_versions = None;
                state.earlier_histories.clear();
                state.offered.clear();
                state.checkpoint_status = Some("Version history is unavailable".into());
            });
            return true;
        }
        let previous = self.runner.state().checkpoint_status.clone();
        self.capture_periodic_if_due();
        self.refresh_checkpoint_status();
        acknowledged || self.runner.state().checkpoint_status != previous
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
            draft_facets: state.editor.draft_facets(),
            saved_facets: state.editor.saved_facets(),
            draft_facets_dirty: state.editor.draft_facets_dirty(),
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
        let facets = source.draft_facets.clone();
        checkpoint.pending = Some((
            checkpoint.hooks.prepare_save(&checkpoint.path, source)?,
            facets,
        ));
        Ok(())
    }

    pub(super) fn finish_checkpoint_save(&mut self, written: bool) {
        let Some(checkpoint) = self.checkpoint.as_mut() else {
            return;
        };
        let Some((ticket, facets)) = checkpoint.pending.take() else {
            return;
        };
        let status = checkpoint
            .hooks
            .finish_save(&ticket, written)
            .unwrap_or_else(|error| error);
        if written {
            checkpoint.facet_acks.push_back((ticket, facets));
            self.acknowledge_facets();
        }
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
        let source = self.checkpoint_source();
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
        let offered = source
            .and_then(|source| checkpoint.hooks.offered_evidence(&checkpoint.path, source))
            .unwrap_or_default();
        let earlier = checkpoint
            .hooks
            .earlier_histories(&checkpoint.path)
            .unwrap_or_default();
        let lineage = checkpoint.hooks.lineage(&checkpoint.path).unwrap_or_default();
        let exchanged = checkpoint.hooks.exchanged();
        let versions = match checkpoint.hooks.versions(&checkpoint.path) {
            Err(_) if !earlier.is_empty() => Ok(Vec::new()),
            versions => versions,
        };
        match versions {
            Ok(versions)
                if checkpoint.hooks.history_available()
                    && checkpoint.hooks.history_generation() == generation =>
            {
                checkpoint.history_generation = Some(generation);
                self.runner.update(|state| {
                    state.opened_version = None;
                    state.review = Default::default();
                    state.kept_versions = Some(versions);
                    state.earlier_histories = earlier;
                    state.lineage = lineage;
                    state.exchanged = exchanged;
                    state.offered = offered;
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

    pub(crate) fn show_as(&mut self, node: uuid::Uuid) {
        if let Some(checkpoint) = &mut self.checkpoint
            && let Some(bridge) = checkpoint.hooks.at_showing(node)
        {
            checkpoint.hooks = Arc::new(bridge);
        }
    }

    pub(super) fn open_checkpoint(&mut self, id: &str, label: String) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        match checkpoint.hooks.open_version(id) {
            Ok((source, context)) if checkpoint.history_current() => self.runner.update(|state| {
                state.opened_version = Some((id.to_owned(), label, source, context));
                state.checkpoint_status = None;
                state.review = Default::default();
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
        let source = self.checkpoint_source();
        let relations = source
            .clone()
            .and_then(|source| {
                checkpoint
                    .hooks
                    .relation_differences(id, &checkpoint.path, source)
            })
            .unwrap_or_default();
        let (comparison, guard) = source
            .and_then(|source| {
                checkpoint
                    .hooks
                    .review_version(id, &checkpoint.path, source)
            })
            .unwrap_or_else(|error| (error, None));
        if checkpoint.history_current() {
            self.runner.update(|state| {
                state.review.kept_comparison = Some(comparison);
                state.review.restore_guard = guard;
                state.review.relations = relations;
                state.review.export_review = None;
            });
        }
    }

    pub(super) fn restore_checkpoint(&mut self, id: &str) {
        let state = self.runner.state();
        let Some(guard) = state.review.restore_guard.clone() else {
            return;
        };
        if !state
            .opened_version
            .as_ref()
            .is_some_and(|(selected, ..)| selected == id)
        {
            return;
        }
        let result = (|| {
            let checkpoint = self
                .checkpoint
                .as_ref()
                .filter(|c| c.history_current())
                .ok_or("Version history is unavailable")?;
            if !matches!(state.status, AuthoringStatus::Current)
                || state.editor.input().composition().is_some()
            {
                return Err(
                    "Finish the current edit or resolve the file conflict before restoring"
                        .to_owned(),
                );
            }
            let prepared = checkpoint.hooks.restore_version(
                id,
                &checkpoint.path,
                self.checkpoint_source()?,
                &guard,
            )?;
            if !checkpoint.history_current() {
                return Err("Version history is unavailable".to_owned());
            }
            Ok(prepared)
        })();
        self.runner.update(|state| {
            state.review.restore_guard = None;
            state.review.export_review = None;
            state.review.kept_comparison = None;
            match result.and_then(|(source, facets)| state.editor.restore_draft(source, facets)) {
                Err(e) => state.checkpoint_status = Some(e),
                Ok(()) => {
                    state.opened_version = None;
                    state.kept_versions = None;
                    state.citations = None;
                    state.derived = None;
                    state.last_intent = None;
                    state.checkpoint_status =
                        Some("Restored to draft. Undo to revert or Save to write the file.".into());
                },
            }
        });
        if self.runner.state().opened_version.is_none() {
            self.text_drag = None;
            self.runner.set_focus(self.source_control());
            self.observe_checkpoint_edit();
        }
    }

    pub(super) fn review_inputs(
        &self,
    ) -> Result<
        (
            Arc<crate::document_versions::Bridge>,
            PathBuf,
            KnotDocumentCheckpointSourceV1,
        ),
        String,
    > {
        let checkpoint = self
            .checkpoint
            .as_ref()
            .ok_or("Only an owning local tile can apply this proposal")?;
        let state = self.runner.state();
        if state.opened_version.is_some()
            || !matches!(state.status, AuthoringStatus::Current)
            || state.editor.input().composition().is_some()
            || !checkpoint.hooks.history_available()
        {
            return Err(
                "Unlock the owning tile and resolve any edit or conflict before review".into(),
            );
        }
        Ok((
            checkpoint.hooks.clone(),
            checkpoint.path.clone(),
            self.checkpoint_source()?,
        ))
    }

    pub(super) fn apply_review(
        &mut self,
        review: &pandect::document::review::Review,
        audience: pandect::document::review::signed::Audience,
        local: pandect::document::review::signed::Actor,
    ) -> Result<pandect::document::review::Applied, String> {
        let (bridge, path, source) = self.review_inputs()?;
        let mut applied = false;
        let receipt = crate::document_versions::paired::apply(
            &bridge,
            &path,
            source,
            review,
            audience,
            local,
            |working, facets| {
                let mut result = Err("Document edit was not applied".into());
                self.runner.update(|state| {
                    result = state.editor.restore_draft(working, facets);
                    if result.is_ok() {
                        applied = true;
                        state.review = Default::default();
                        state.kept_versions = None;
                        state.citations = None;
                        state.derived = None;
                        state.last_intent = None;
                        state.checkpoint_status =
                            Some("Accepted edit applied to draft. Save separately.".into());
                    }
                });
                result
            },
        );
        if applied {
            self.runner.set_focus(self.source_control());
            self.observe_checkpoint_edit();
        }
        receipt
    }

    pub(super) fn review_export(&mut self, id: &str, kind: &'static str) {
        let Some(c) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        if !self
            .runner
            .state()
            .opened_version
            .as_ref()
            .is_some_and(|(selected, ..)| selected == id)
        {
            return;
        }
        let review = c.hooks.preview_export(id, kind);
        if !c.history_current() {
            return;
        }
        self.runner.update(|state| {
            state.review.restore_guard = None;
            state.review.kept_comparison = None;
            state.review.export_review = None;
            match review {
                Ok((text, guard)) => {
                    state.review.export_review = Some((kind, text, guard));
                    state.checkpoint_status = None;
                },
                Err(e) => state.checkpoint_status = Some(e),
            }
        });
    }

    pub(super) fn write_export(&mut self, id: &str) {
        let Some(c) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        let state = self.runner.state();
        if !state
            .opened_version
            .as_ref()
            .is_some_and(|(selected, ..)| selected == id)
        {
            return;
        }
        let Some((kind, _, guard)) = &state.review.export_review else {
            return;
        };
        let file = match *kind {
            "file" if state.format == Some(knot_document::DocumentFormat::Markdown) => "version.md",
            "file" => "version.djot",
            "trig" => "context.trig",
            "nquads" => "context.nq",
            "context" | "portable" => "version-bundle",
            _ => return,
        };
        let title = if matches!(*kind, "context" | "portable") {
            "Name a new folder for the public bundle"
        } else {
            "Export to a new file"
        };
        let Some(destination) = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(file)
            .save_file()
        else {
            return;
        };
        if !c.history_current() {
            return;
        }
        let status = c
            .hooks
            .export_version(id, &destination, kind, guard)
            .unwrap_or_else(|e| e);
        self.runner.update(|state| {
            state.review.export_review = None;
            state.checkpoint_status = Some(status);
        });
    }

    pub(super) fn release_checkpoint(&mut self, id: &str) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        match checkpoint.hooks.release_version(id) {
            Ok(()) => self.runner.update(|state| {
                state.opened_version = None;
                state.review = Default::default();
                state.kept_versions = None;
                state.checkpoint_status = Some("Version released".into());
            }),
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }
}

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
