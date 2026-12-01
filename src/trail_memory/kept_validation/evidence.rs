// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use incipit_session::IncipitSessions;
use graphshell_host::pinned_shacl::{
    PinnedValidationError, ValidationRevision, require_current_revision,
};

use super::*;
use crate::swatch_pane::validation::{EvidenceResponse, EvidenceTarget};

pub struct EvidenceRequest {
    pub generation: Uuid,
    pub pane: PaneId,
    pub target: EvidenceTarget,
    pub revision: ValidationRevision,
    pub historical: Option<Uuid>,
    pub directory: PathBuf,
}

impl EvidenceRequest {
    pub(super) fn run(
        self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        limits: &Result<StorageLimits, String>,
    ) -> EvidenceResponse {
        let result = self.check(directory, generation, custody, limits);
        EvidenceResponse {
            generation: self.generation,
            pane: self.pane,
            target: self.target,
            result,
        }
    }

    fn check(
        &self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        limits: &Result<StorageLimits, String>,
    ) -> Result<(), String> {
        if self.generation != generation
            || self.directory != directory
            || !in_session_directory(directory, &self.target.source)
        {
            return Err("The finding belongs to another session opening or attachment.".into());
        }
        let custody = custody.ok_or("Unlock the profile to open finding evidence.")?;
        let epoch = custody.snapshot();
        if epoch.is_none() {
            return Err("Unlock the profile to open finding evidence.".into());
        }
        let journal = journal_path(directory, &self.target.source.key.annotation_manifest);
        if !journal.is_dir() {
            return Err("The source journal is unavailable.".into());
        }
        let limit = limits.as_ref().map_err(Clone::clone)?.operation_read.max_value_bytes;
        let result = pollster::block_on(check_revision(
            &journal, custody, &self.revision, self.historical, limit,
        ));
        if !custody.remains_current(epoch) {
            return Err("Profile custody changed before the evidence could be opened.".into());
        }
        result
    }
}

async fn check_revision(
    journal: &Path,
    custody: &SourceCustody,
    revision: &ValidationRevision,
    historical: Option<Uuid>,
    history_limit: usize,
) -> Result<(), String> {
    let disk = DirectoryBackend::open(journal).map_err(|error| error.to_string())?;
    let backend = sporran::WalletSealedBackend::with_sealer(disk, custody.sealer.clone());
    let history = history::History::load(&backend, history_limit).await?;
    let sessions = MereSessions::new(backend);
    let manifest = sessions
        .latest_live()
        .await
        .map_err(|error| error.to_string())?
        .ok_or("The source journal is unavailable.")?;
    let session = sessions
        .open(manifest.session_id)
        .await
        .map_err(|error| error.to_string())?;
    if let Some(id) = historical {
        if history.selected != Some(id) || !history.entry(id)?.matches(revision) {
            return Err("The selected historical validation has changed.".into());
        }
        let mut cursor = session.journal().live_cursor();
        cursor.0 = revision.cursor.0;
        let pin = session.pin(cursor).map_err(|error| error.to_string())?;
        return if pin.revision_identity() == *revision {
            Ok(())
        } else {
            Err("The saved validation revision no longer matches its journal.".into())
        };
    }
    if history.selected.is_some() {
        return Err("The selected validation has changed.".into());
    }
    require_current_revision(revision, &session).map_err(|error| match error {
        PinnedValidationError::Stale { current, .. } => format!(
            "The source journal is now at cursor {}. Reopen validation for this capture to open its evidence.",
            current.cursor.0,
        ),
        error => error.to_string(),
    })
}
