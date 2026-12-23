use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gemot_site::address::KnotAddress;
use gemot_site::clip_file::ClipLink;
use gemot_site::named::open_named_folder;
use gemot_site::shared_link::{Shared, SharedError, SharedKind, open_shared, open_shared_as};
use url::{Host, Url};

use crate::action::FetchedPage;
use crate::graph_coop::live_link::LiveLink;
use crate::knot_authoring::ReaderKeys;

#[derive(Default)]
pub struct SeenClips {
    folder: Option<PathBuf>,
    evidence: HashMap<[u8; 32], Vec<u8>>,
    reader: Option<Arc<dyn ReaderKeys>>,
    live: HashMap<String, LiveLink>,
}

impl std::fmt::Debug for SeenClips {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeenClips")
            .field("folder", &self.folder)
            .field("reader", &self.reader.is_some())
            .finish_non_exhaustive()
    }
}

pub(crate) fn safe_to_ask(url: &Url) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let loopback = match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    };
    url.scheme() == "https" || (url.scheme() == "http" && loopback)
}

pub(crate) fn clip_file_url(address: &str) -> Option<String> {
    let link = ClipLink::parse(address)?;
    let page = Url::parse(link.page.as_deref()?).ok()?;
    if !safe_to_ask(&page) {
        return None;
    }
    let mut file = page.join(&link.file_name()?).ok()?;
    file.set_query(None);
    Some(file.into())
}

fn refused(error: &SharedError) -> String {
    if error.not_the_file() {
        "The site did not give the signed file, or it was changed".into()
    } else {
        error.to_string()
    }
}

fn plain(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let marked = c.is_ascii_punctuation().then_some('\\');
            marked
                .into_iter()
                .chain([if c.is_control() { ' ' } else { c }])
        })
        .collect()
}

impl SeenClips {
    pub fn kept_in(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            ..Self::default()
        }
    }

    /// Opens links locked to named people as `reader` from now on.
    pub fn read_as(&mut self, reader: Option<Arc<dyn ReaderKeys>>) {
        self.reader = reader;
        self.live.clear();
    }

    /// The invitation the link at `address` opened to.
    pub(crate) fn live(&self, address: &str) -> Option<&LiveLink> {
        self.live.get(address)
    }

    fn open_locked(
        &self,
        address: &KnotAddress,
        file: &[u8],
        remembered: Option<&[u8]>,
    ) -> Result<(Shared, Option<LiveLink>), String> {
        let reader = (self.reader.as_ref())
            .ok_or("This is only for the people it names. Unlock your profile to open it")?;
        let secret = reader.reader_secret()?;
        if SharedKind::of(address) == SharedKind::Clip {
            return open_shared_as(address, file, &secret, remembered)
                .map(|clip| (clip, None))
                .map_err(|error| refused(&error));
        }
        let opened = open_named_folder(address, file, &secret, remembered)
            .map_err(|error| refused(&SharedError::Folder(error)))?;
        let live = LiveLink::within(&opened.folder).transpose()?;
        Ok((Shared::from(opened), live))
    }

    fn file(&self, publisher: &[u8; 32]) -> Option<PathBuf> {
        let name = blake3::Hash::from_bytes(*publisher).to_hex();
        Some(self.folder.as_ref()?.join(name.as_str()))
    }

    fn remembered(&mut self, publisher: &[u8; 32]) -> Result<Option<Vec<u8>>, String> {
        if let Some(evidence) = self.evidence.get(publisher) {
            return Ok(Some(evidence.clone()));
        }
        let Some(file) = self.file(publisher) else {
            return Ok(None);
        };
        match std::fs::read(file) {
            Ok(evidence) => Ok(Some(evidence)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!(
                "What was seen from this publisher before cannot be read: {error}"
            )),
        }
    }

    fn remember(&mut self, publisher: [u8; 32], evidence: Vec<u8>) {
        if let (Some(folder), Some(file)) = (&self.folder, self.file(&publisher)) {
            let part = file.with_extension("part");
            let kept = std::fs::create_dir_all(folder)
                .and_then(|()| std::fs::write(&part, &evidence))
                .and_then(|()| std::fs::rename(&part, &file));
            if let Err(error) = kept {
                tracing::warn!(%error, "a clip publisher's history was not kept");
            }
        }
        self.evidence.insert(publisher, evidence);
    }

    pub(crate) fn open(&mut self, address: &str, file: &[u8]) -> Result<FetchedPage, String> {
        let link = ClipLink::parse(address).ok_or("This is not a clip link")?;
        let publisher = *link.address.log_key().ok_or("This is not a clip link")?;
        let remembered = self.remembered(&publisher)?;
        let remembered = remembered.as_deref();
        let (opened, live) = match open_shared(&link.address, file, remembered) {
            Err(error) if error.sealed() => self.open_locked(&link.address, file, remembered),
            opened => opened
                .map(|opened| (opened, None))
                .map_err(|error| refused(&error)),
        }?;
        self.remember(publisher, opened.evidence);
        let mut body = String::new();
        if let Some(title) = opened
            .title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
        {
            body.push_str(&format!("# {}\n\n", plain(title)));
        }
        let newer = if opened.newer.is_some() {
            " Its publisher has a newer edition."
        } else {
            ""
        };
        if let Some(source) = &opened.source_url {
            body.push_str(&format!("Clipped from {}\n\n", plain(source)));
        }
        body.push_str(&format!(
            "This {} is unchanged since key {} signed it.{newer}\n\n---\n\n{}",
            live.as_ref().map_or(opened.kind.noun(), |_| "invitation"),
            blake3::Hash::from_bytes(publisher).to_hex(),
            live.as_ref().map_or(opened.markdown, LiveLink::page)
        ));
        match live {
            Some(live) => self.live.insert(address.into(), live),
            None => self.live.remove(address),
        };
        Ok(FetchedPage::text(Some("text/markdown".into()), body))
    }
}

pub(crate) fn clip_refusal(why: &str) -> FetchedPage {
    FetchedPage::text(
        Some("text/markdown".into()),
        format!(
            "**This link can't be opened.**\n\n{}.\n",
            plain(why.trim_end_matches('.'))
        ),
    )
}

pub(crate) fn clip_title(address: &str, body: &str) -> Option<String> {
    clip_file_url(address)?;
    let title = body.lines().next()?.strip_prefix("# ")?;
    let mut escaped = false;
    Some(
        title
            .chars()
            .filter(|c| {
                escaped = *c == '\\' && !escaped;
                !escaped
            })
            .collect(),
    )
}
