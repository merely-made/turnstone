use std::collections::HashMap;
use std::path::PathBuf;

use gemot_site::clip_file::ClipLink;
use gemot_site::shared_link::open_shared;
use url::{Host, Url};

use crate::action::FetchedPage;

#[derive(Debug, Default)]
pub struct SeenClips {
    folder: Option<PathBuf>,
    evidence: HashMap<[u8; 32], Vec<u8>>,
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
            evidence: HashMap::new(),
        }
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
        let opened = open_shared(&link.address, file, remembered.as_deref()).map_err(|error| {
            if error.not_the_file() {
                "The site did not give the signed file, or it was changed".into()
            } else {
                error.to_string()
            }
        })?;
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
            opened.kind.noun(),
            blake3::Hash::from_bytes(publisher).to_hex(),
            opened.markdown
        ));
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
