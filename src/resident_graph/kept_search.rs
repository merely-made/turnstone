// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The search the resident pane publishes over its kept pages (synthesis plan
//! D56). The pane answers a query with rows from the pages it holds and takes
//! back the row a follower picked, handing that page to the host to open as a
//! kept copy (D57). A follower's query and pick are admitted against what the
//! pane would publish now, as controls are.

use std::sync::Arc;

use cambium::{
    STALE_SEARCH, SurfaceSearch, SurfaceSearchActivation, SurfaceSearchQuery, SurfaceSearchRow,
    SurfaceSearchRows,
};
use graphshell_host::goal_surface::RetainedPage;
use mere_view::ViewStatus;

use super::{State, kept, worker};

const LABEL: &str = "Kept pages";
const PROMPT: &str = "Search kept pages";
/// Said after the summary when the held pages are not all there is.
const PARTIAL: &str = "The resident's read limit excluded some kept material.";

/// `summary`, with the read-limit sentence after it when `partial`.
fn with_partial(summary: String, partial: bool) -> String {
    match (summary.is_empty(), partial) {
        (_, false) => summary,
        (true, true) => PARTIAL.into(),
        (false, true) => format!("{summary} {PARTIAL}"),
    }
}

/// One kept page at one version, as the pane hands it to the host to open:
/// what the page's tile needs and nothing to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCopy {
    /// The live page's address.
    pub address: String,
    pub title: Option<String>,
    /// The version of `text` (blake3 hex).
    pub version: String,
    pub text: String,
    /// The resident domain whose graph kept the page.
    pub domain: String,
}

/// How the pane asks the host to open a kept copy.
pub(crate) type OpenKept = Arc<dyn Fn(KeptCopy) + Send + Sync>;

/// The kept copy of page's current version, held for domain.
pub(super) fn copy_of(page: &RetainedPage, domain: &str) -> Option<KeptCopy> {
    Some(KeptCopy {
        address: page.url.clone(),
        title: page.title.clone(),
        version: page.current.clone(),
        text: page.versions.get(&page.current)?.clone(),
        domain: domain.to_owned(),
    })
}

/// The rows last answered, with the search revision they answered.
pub(super) type Answered = (String, SurfaceSearchRows);

impl State {
    /// Offered while the resident is ready and keeping is known.
    pub(super) fn published_search(&self) -> Option<SurfaceSearch> {
        if self.connection.is_none() || !matches!(self.model.status, ViewStatus::Ready) {
            return None;
        }
        self.kept.keeping()?;
        Some(SurfaceSearch {
            revision: format!("{}:{}", self.layout_epoch, self.kept.generation()),
            label: LABEL.into(),
            prompt: PROMPT.into(),
        })
    }

    /// Answer `query` from the pages held now. Empty text answers nothing and
    /// asks the resident for fresh pages when it is idle.
    pub(super) fn search(
        &mut self,
        query: SurfaceSearchQuery,
    ) -> Result<SurfaceSearchRows, String> {
        let published = self.published_search().ok_or(STALE_SEARCH)?;
        published.admit(&query)?;
        let text = query.text.trim();
        let revision = format!("{}|{text}", published.revision);
        let mut rows = if text.is_empty() {
            if self.requested == self.completed {
                self.send(worker::Request::Kept(kept::Request::Read));
            }
            SurfaceSearchRows {
                revision,
                rows: Vec::new(),
                summary: String::new(),
            }
        } else {
            let limit = query.limit.min(kept::RESULT_LIMIT);
            let hits = self
                .kept
                .pages()
                .map_or_else(Vec::new, |pages| kept::search(pages, text));
            let rows: Vec<SurfaceSearchRow> = hits
                .iter()
                .take(limit)
                .filter_map(|hit| {
                    let page = self.kept.page(&hit.key)?;
                    Some(SurfaceSearchRow {
                        id: hit.key.clone(),
                        title: page.title.clone().unwrap_or_else(|| page.url.clone()),
                        detail: page
                            .title
                            .as_ref()
                            .filter(|title| *title != &page.url)
                            .map(|_| page.url.clone()),
                    })
                })
                .collect();
            let summary = kept::summary(
                rows.len(),
                hits.len() > rows.len(),
                self.kept.pages().is_some(),
            );
            SurfaceSearchRows {
                revision,
                rows,
                summary,
            }
        };
        rows.summary = with_partial(rows.summary, self.kept.partial());
        self.kept.answered = Some((published.revision, rows.clone()));
        Ok(rows)
    }

    /// Hand the picked page to the host as a kept copy.
    pub(super) fn activate_search_row(
        &mut self,
        activation: SurfaceSearchActivation,
    ) -> Result<(), String> {
        let published = self.published_search().ok_or(STALE_SEARCH)?;
        let (revision, rows) = self.kept.answered.as_ref().ok_or(STALE_SEARCH)?;
        if *revision != published.revision {
            return Err(STALE_SEARCH.into());
        }
        let id = rows.admit(&activation)?.id.clone();
        let copy = self
            .kept
            .page(&id)
            .and_then(|page| copy_of(page, &self.domain))
            .ok_or("That result is no longer offered.")?;
        (self.open_kept)(copy);
        Ok(())
    }
}

#[cfg(test)]
#[path = "kept_search_tests.rs"]
mod tests;
