use super::*;

impl KnotDocumentSession {
    pub(in crate::knot_authoring) fn settle_history(&mut self, earlier: Option<usize>) {
        let Some(checkpoint) = self.checkpoint.as_mut().filter(|c| c.history_current()) else {
            return;
        };
        let state = self.runner.state();
        let choice = earlier.and_then(|index| state.earlier_histories.get(index));
        if earlier.is_some() && choice.is_none() {
            return;
        }
        let settled = checkpoint
            .hooks
            .settle_history(&checkpoint.path, choice.map(|(candidate, _)| candidate));
        checkpoint.enrolled |= settled.is_ok();
        let status = match settled {
            Ok(()) if earlier.is_some() => "This file continues its earlier history".into(),
            Ok(()) => "This file has a separate history".into(),
            Err(error) => error,
        };
        self.list_checkpoints();
        self.runner
            .update(|state| state.checkpoint_status = Some(status));
    }

    pub(in crate::knot_authoring) fn edit_from_checkpoint(&mut self, id: &str) -> Option<String> {
        let checkpoint = self.checkpoint.as_ref().filter(|c| c.history_current())?;
        let extension = match self.runner.state().format? {
            knot_document::DocumentFormat::Markdown => "md",
            _ => "djot",
        };
        let vault = crate::document_versions::vault::place(checkpoint.path.to_str()?).is_some();
        let stem = if vault { "Vault document" } else { checkpoint.path.file_stem()?.to_str()? };
        let mut dialog = rfd::FileDialog::new();
        if !vault {
            dialog = dialog.set_directory(checkpoint.path.parent()?);
        }
        let destination = dialog
            .set_title("Name the new document")
            .set_file_name(format!("{stem} (from version).{extension}"))
            .save_file()?;
        self.branch_checkpoint(id, &destination)
    }

    /// Returns the new document's address when this tile can open it without losing a draft.
    pub(in crate::knot_authoring) fn branch_checkpoint(&mut self, id: &str, destination: &std::path::Path) -> Option<String> {
        let checkpoint = self.checkpoint.as_ref().filter(|c| c.history_current())?;
        let made = checkpoint.hooks.edit_from(id, destination).and_then(|()| {
            url::Url::from_file_path(destination)
                .map_err(|()| "The new document has no absolute address".to_owned())
        });
        let dirty = self.runner.state().editor.is_dirty();
        let status = match &made {
            Ok(_) if dirty => format!(
                "New document written to {}. This draft is still unsaved here.",
                destination.display()
            ),
            Ok(_) => "New document written".into(),
            Err(error) => error.clone(),
        };
        self.runner
            .update(|state| state.checkpoint_status = Some(status));
        made.ok().filter(|_| !dirty).map(|url| url.to_string())
    }

    pub(in crate::knot_authoring) fn choose_evidence(&mut self, id: &str, keep: bool) {
        let Some(checkpoint) = &self.checkpoint else {
            return;
        };
        checkpoint
            .hooks
            .choose_evidence(&checkpoint.path, id, keep);
        self.runner.update(|state| {
            if let Some(offer) = state.offered.iter_mut().find(|offer| offer.id == id) {
                offer.chosen = keep;
            }
        });
    }

    pub(in crate::knot_authoring) fn change_relation(&mut self, version: &str, index: usize) {
        let Some(checkpoint) = self.checkpoint.as_ref().filter(|c| c.history_current()) else {
            return;
        };
        let Some(reviewed) = self.runner.state().review.relations.get(index).cloned() else {
            return;
        };
        let confirmed = self.checkpoint_source().and_then(|source| {
            checkpoint
                .hooks
                .confirm_relation(version, &checkpoint.path, source, &reviewed)
        });
        match confirmed {
            Ok(choice) => self.checkpoint.as_mut().expect("checked above").relation = Some(choice),
            Err(error) => self
                .runner
                .update(|state| state.checkpoint_status = Some(error)),
        }
    }

    /// A confirmed relationship choice for the graph's owner to carry out.
    pub(crate) fn take_relation(
        &mut self,
    ) -> Option<crate::document_versions::relations::Choice> {
        self.checkpoint.as_mut()?.relation.take()
    }

    pub(crate) fn relation_changed(&mut self, changed: bool) {
        let opened = self.runner.state().opened_version.as_ref();
        if let Some(id) = opened.map(|(id, ..)| id.clone()).filter(|_| changed) {
            self.compare_checkpoint(&id);
        }
        let status = if changed {
            "Relationship changed"
        } else {
            "The graph did not accept that change. Focus this document and compare again."
        };
        self.runner
            .update(|state| state.checkpoint_status = Some(status.into()));
    }
}
