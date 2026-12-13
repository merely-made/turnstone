// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Reverse citation lookup over saved local Knot documents attached to the
//! reader target's graph. The graph supplies candidates and the hosted notes
//! directory bounds the worker's reads.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use knot_document::DocumentFormat;
use url::Url;

use super::Shell;
use crate::app::research_note_arms::NoteChoice;
use crate::saved_sources::Target;

#[derive(Clone)]
pub(super) struct ReaderNoteCitation {
    pub note: NoteChoice,
    pub graph_instance: uuid::Uuid,
    pub note_label: String,
    pub revision: blake3::Hash,
    pub occurrence_id: String,
    pub ordinal: usize,
    pub note_range: Range<usize>,
}

#[derive(Default)]
pub(super) struct ReaderNoteResult {
    pub rows: Vec<ReaderNoteCitation>,
    pub skipped: usize,
    pub interrupted: bool,
}

impl ReaderNoteResult {
    fn interrupted() -> Self {
        Self {
            interrupted: true,
            ..Self::default()
        }
    }
}

pub(super) struct ReaderNoteLookup {
    target: Target,
    generation: uuid::Uuid,
    graph_instance: uuid::Uuid,
    cancelled: Arc<AtomicBool>,
    replies: Receiver<ReaderNoteResult>,
}

impl Drop for ReaderNoteLookup {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

struct Candidate {
    note: NoteChoice,
    title: String,
    path: PathBuf,
}

impl Shell {
    pub(super) fn start_reader_note_lookup(
        &self,
        target: &Target,
    ) -> Result<ReaderNoteLookup, String> {
        let generation = self.app.source_capture_generation;
        let root = self
            .knot_notes_root
            .clone()
            .ok_or("Local Knot notes are unavailable.")?;
        let graph_instance = self
            .reader_note_graph_instance(target)
            .ok_or("This saved passage is no longer open in its owning session.")?;
        let runtime = self
            .app
            .graph_runtimes
            .get(target.key.graph)
            .expect("verified reader graph exists");
        let mut candidates: Vec<_> = runtime
            .canvas
            .graph()
            .nodes()
            .filter_map(|(_, node)| {
                let path = local_document_path(node.url())?;
                Some(Candidate {
                    note: NoteChoice {
                        generation,
                        context_admission: self.app.pane_context.admission(),
                        session: target.key.session,
                        graph: target.key.graph,
                        member: node.id,
                        address: node.url().to_owned(),
                    },
                    title: node.title.clone(),
                    path,
                })
            })
            .collect();
        candidates.sort_unstable_by(|a, b| {
            (&a.note.address, a.note.member).cmp(&(&b.note.address, b.note.member))
        });
        let max_bytes = std::env::var("TURNSTONE_KNOT_MAX_BYTES")
            .ok()
            .and_then(|limit| limit.parse().ok())
            .unwrap_or(8 * 1024 * 1024);
        let (sender, replies) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();
        let worker_target = target.clone();
        let citation_index = self
            .knot_evidence_root
            .as_ref()
            .map(knot::KnotClipCitationIndex::new);
        let wake = self.fetch_wake.clone();
        std::thread::Builder::new()
            .name("turnstone-note-citations".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| {
                    saved_note_citations(
                        &root,
                        candidates,
                        &worker_target,
                        graph_instance,
                        max_bytes,
                        &worker_cancelled,
                        citation_index.as_ref(),
                    )
                })
                .unwrap_or_else(|_| ReaderNoteResult::interrupted());
                if !worker_cancelled.load(Ordering::Relaxed) && sender.send(result).is_ok() {
                    wake();
                }
            })
            .map_err(|error| format!("Could not start the local note lookup: {error}"))?;
        Ok(ReaderNoteLookup {
            target: target.clone(),
            generation,
            graph_instance,
            cancelled,
            replies,
        })
    }

    pub(super) fn poll_reader_note_lookup(
        &self,
        lookup: &mut ReaderNoteLookup,
    ) -> Option<ReaderNoteResult> {
        if lookup.generation != self.app.source_capture_generation || self.private_reader_waiting()
        {
            lookup.cancelled.store(true, Ordering::Relaxed);
            return Some(ReaderNoteResult::interrupted());
        }
        let mut result = match lookup.replies.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return Some(ReaderNoteResult::interrupted()),
        };
        if self.reader_note_graph_instance(&lookup.target) != Some(lookup.graph_instance) {
            return Some(ReaderNoteResult::interrupted());
        }
        let runtime = self.app.graph_runtimes.get(lookup.target.key.graph)?;
        result.rows.retain(|row| {
            runtime
                .canvas
                .graph()
                .get_node_by_id(row.note.member)
                .is_some_and(|(_, node)| node.url() == row.note.address)
        });
        for row in &mut result.rows {
            row.note.context_admission = self.app.pane_context.admission();
        }
        Some(result)
    }

    fn reader_note_graph_instance(&self, target: &Target) -> Option<uuid::Uuid> {
        if self.private_reader_waiting()
            || target.selector.is_none()
            || target.key.session != self.app.session_id
            || !self.app.saved_source_admitted(&target.key)
            || !self.app.saved_readers.values().any(|reader| {
                &reader.target == target && reader.content.is_some() && reader.error.is_none()
            })
        {
            return None;
        }
        let runtime = self.app.graph_runtimes.get(target.key.graph)?;
        (runtime.session == Some(target.key.session)).then_some(runtime.instance)
    }
}

fn local_document_path(address: &str) -> Option<PathBuf> {
    if !address.starts_with("file:///") || !crate::knot_authoring::is_knot_address(address) {
        return None;
    }
    let url = Url::parse(address).ok()?;
    let path = url.to_file_path().ok()?;
    (Url::from_file_path(&path).ok()?.as_str() == address).then_some(path)
}

fn saved_note_citations(
    root: &Path,
    candidates: Vec<Candidate>,
    target: &Target,
    graph_instance: uuid::Uuid,
    max_bytes: u64,
    cancelled: &AtomicBool,
    citation_index: Option<&knot::KnotClipCitationIndex>,
) -> ReaderNoteResult {
    let Ok(configured_root) = std::path::absolute(root) else {
        return ReaderNoteResult::interrupted();
    };
    let Ok(root) = configured_root.canonicalize() else {
        return ReaderNoteResult::interrupted();
    };
    let mut seen = HashSet::new();
    let mut result = ReaderNoteResult::default();
    for candidate in candidates {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let path = match admitted_note_path(&configured_root, &root, &candidate.path) {
            Ok(Some(path)) => path,
            Ok(None) => continue,
            Err(()) => {
                result.skipped += 1;
                continue;
            },
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let Some(source) = read_note(&path, max_bytes) else {
            result.skipped += 1;
            continue;
        };
        let revision = blake3::hash(source.as_bytes());
        let context = citation_index.map_or(Ok(Vec::new()), |index| {
            index.citations(&candidate.note.address, &source)
        });
        let Ok(inventory) = context.and_then(|context| {
            crate::knot_saved_citations::inventory_with_context(&source, revision, context)
        }) else {
            result.skipped += 1;
            continue;
        };
        let relative = path.strip_prefix(&root).expect("verified note path");
        let title = source
            .trim_start_matches('\u{feff}')
            .trim_start()
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("# "))
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or(candidate.title.trim());
        let note_label = if title.is_empty()
            || relative.file_name().and_then(|name| name.to_str()) == Some(title)
        {
            relative.display().to_string()
        } else {
            format!("{title} · {}", relative.display())
        };
        result
            .rows
            .extend(inventory.occurrences.into_iter().filter_map(|occurrence| {
                if &occurrence.target != target {
                    return None;
                }
                Some(ReaderNoteCitation {
                    note: candidate.note.clone(),
                    graph_instance,
                    note_label: note_label.clone(),
                    revision,
                    occurrence_id: occurrence.id,
                    ordinal: occurrence.ordinal,
                    note_range: occurrence.note_range?,
                })
            }));
    }
    result
}

fn hidden_note_path(relative: &Path) -> bool {
    relative.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .is_some_and(|name| name.starts_with('.') || matches!(name, "target" | "node_modules"))
    })
}

fn is_native_note_file(path: &Path) -> bool {
    matches!(
        DocumentFormat::from_path(path),
        Some(DocumentFormat::Markdown | DocumentFormat::Djot)
    )
}

fn admitted_note_path(
    configured_root: &Path,
    root: &Path,
    path: &Path,
) -> Result<Option<PathBuf>, ()> {
    let relative = path
        .strip_prefix(configured_root)
        .or_else(|_| path.strip_prefix(root))
        .ok();
    if !is_native_note_file(path) || relative.is_some_and(hidden_note_path) {
        return Ok(None);
    }
    let path = match path.canonicalize() {
        Ok(path) => path,
        Err(_) if relative.is_some() => return Err(()),
        Err(_) => return Ok(None),
    };
    let Ok(relative) = path.strip_prefix(root) else {
        return Ok(None);
    };
    // Match the hosted directory's default exclusions as well as its local
    // format and regular-file admission. This does not enumerate that directory.
    if !is_native_note_file(&path)
        || hidden_note_path(relative)
        || !path.metadata().map_err(|_| ())?.is_file()
    {
        return Ok(None);
    }
    Ok(Some(path))
}

fn read_note(path: &Path, max_bytes: u64) -> Option<String> {
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    let mut source = String::new();
    (&file)
        .take(max_bytes.saturating_add(1))
        .read_to_string(&mut source)
        .ok()?;
    let after = file.metadata().ok()?;
    (source.len() as u64 == after.len()
        && after.len() <= max_bytes
        && metadata.len() == after.len()
        && metadata.modified().ok() == after.modified().ok())
    .then_some(source)
}

#[cfg(test)]
#[path = "reader_note_citations_tests.rs"]
mod tests;
