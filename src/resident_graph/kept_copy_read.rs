// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Reading a kept copy's text again from the resident that kept it (synthesis
//! plan D61). A kept copy tile restored after a restart remembers its graph,
//! page and version; this opens the graph's route once, reads the kept pages
//! once the way `Kept links` does, picks the page and version asked for and
//! reports once. It holds nothing and fetches nothing.

use graphshell_host::goal_surface::RetainedPage;

use super::{KeptCopy, kept, kept_links, resident_route};

/// Why a read gave no text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The resident was not reached, or its answer was not kept pages: the
    /// reason, in the resident's or the route's own words.
    Unreached(String),
    /// The resident answered and holds no text for that page at that version;
    /// `partial` when its read limit left kept material out of the answer.
    Missing { partial: bool },
}

/// The kept copy of the page at `address` at `version` among `pages`, kept by
/// the graph of resident `domain`. The version need not be the page's current
/// one, only held. `partial` says the resident's read limit cut the answer.
pub(super) fn pick<'a>(
    pages: impl IntoIterator<Item = &'a RetainedPage>,
    partial: bool,
    address: &str,
    version: &str,
    domain: &str,
) -> Result<KeptCopy, Unread> {
    pages
        .into_iter()
        .filter(|page| page.url == address)
        .find_map(|page| {
            Some(KeptCopy {
                address: page.url.clone(),
                title: page.title.clone(),
                version: version.to_owned(),
                text: page.versions.get(version)?.clone(),
                domain: domain.to_owned(),
            })
        })
        .ok_or(Unread::Missing { partial })
}

/// What one read of the kept pages gives for the page asked for.
fn settle(
    reply: &kept::Reply,
    address: &str,
    version: &str,
    domain: &str,
) -> Result<KeptCopy, Unread> {
    if let Err(reason) = reply.pages() {
        return Err(Unread::Unreached(reason.to_owned()));
    }
    let mut panel = kept::Panel::default();
    panel.apply(reply);
    let held: Vec<&RetainedPage> = panel
        .pages()
        .map(|pages| pages.sources().into_iter().map(|(_, page)| page).collect())
        .unwrap_or_default();
    pick(held, panel.partial(), address, version, domain)
}

async fn read(domain: &str, address: &str, version: &str) -> Result<KeptCopy, Unread> {
    let route = resident_route(domain).map_err(Unread::Unreached)?;
    let (mut client, graph) = kept_links::open_graph(&route)
        .await
        .map_err(Unread::Unreached)?;
    let reply = kept_links::read_pages(&mut client, graph.as_ref()).await;
    kept_links::close(client).await;
    settle(&reply.map_err(Unread::Unreached)?, address, version, domain)
}

/// Start a thread that reads the page at `address` at `version` from the
/// graph of resident `domain` and calls `done` once with the copy or the
/// reason there is none. `Err` only when the thread could not start, with
/// `done` not called.
pub(crate) fn read_kept_copy(
    domain: String,
    address: String,
    version: String,
    done: impl FnOnce(Result<KeptCopy, Unread>) + Send + 'static,
) -> Result<(), String> {
    std::thread::Builder::new()
        .name("turnstone-kept-copy".into())
        .spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| Unread::Unreached(error.to_string()))
                .and_then(|runtime| runtime.block_on(read(&domain, &address, &version)));
            done(result);
        })
        .map(|_| ())
        .map_err(|error| format!("Could not start the kept copy reader: {error}"))
}

#[cfg(test)]
#[path = "kept_copy_read_tests.rs"]
mod tests;
