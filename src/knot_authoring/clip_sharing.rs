use std::path::{Path, PathBuf};

use gemot_site::address::KnotAddress;
use gemot_site::clip_file::{ClipLink, pack_clip};
use gemot_site::clip::{ClipPayloadV1, clip_address};
use gemot_site::named::{name_clip, pack_named_clip};
use gemot_site::shared_link::{open_shared, open_shared_as};
use serde::Deserialize;

use super::clip_edition::SHARING_TOOL;
use super::{ClipSigning, ForPeople, SignedClip};

pub const FOLDER_SETTINGS: &str = "clip-folder.toml";
const NEW_SETTINGS: &str = "\
# The web address of open.html in this folder once the folder is online,
# such as https://example.com/clips/open.html. Links to clips start with it.
page = \"\"
";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderSettings {
    page: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedClip {
    pub file: PathBuf,
    pub link: String,
}

/// Whether the shared file's web address gives the file yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipOnline {
    Online,
    NoAnswer,
    SomethingElse,
}

impl ClipOnline {
    pub fn check(file: &Path, answer: Option<&[u8]>) -> Self {
        match (answer, std::fs::read(file)) {
            (None, _) => Self::NoAnswer,
            (Some(answer), Ok(kept)) if answer == kept => Self::Online,
            _ => Self::SomethingElse,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::NoAnswer => "no-answer",
            Self::SomethingElse => "something-else",
        }
    }

    pub fn advice(self, url: &str, file: &Path) -> Option<String> {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let problem = match self {
            Self::Online => return None,
            Self::NoAnswer => "isn't online yet",
            Self::SomethingElse => "isn't what its web address gives",
        };
        Some(format!(
            "The signed file {problem}. Upload {name} so it opens at\n{url}\n\nCopy the link anyway?"
        ))
    }
}

impl ClipSigning {
    pub fn newest(&self) -> Option<SignedClip> {
        self.issued().into_iter().max_by_key(|clip| {
            open_signed(clip).map_or(0, |edition| edition.body.provenance.created_ms)
        })
    }
}

fn open_signed(clip: &SignedClip) -> Option<gemot_site::editions::Edition> {
    let address = KnotAddress::parse(&clip.address).ok()?;
    let operations = std::slice::from_ref(&clip.operation);
    gemot_site::clip::open_clip(&address, operations, &clip.payload)
        .ok()
        .map(|frame| frame.edition)
}

fn page_in(folder: &Path) -> Result<Option<String>, String> {
    let path = folder.join(FOLDER_SETTINGS);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&path, NEW_SETTINGS).map_err(|error| error.to_string())?;
            return Ok(None);
        },
        Err(error) => return Err(error.to_string()),
    };
    let settings: FolderSettings =
        toml::from_str(&text).map_err(|error| format!("{FOLDER_SETTINGS}: {}", error.message()))?;
    let page = settings.page.trim();
    if page.is_empty() {
        return Ok(None);
    }
    let url = url::Url::parse(page).map_err(|error| format!("{FOLDER_SETTINGS}: {error}"))?;
    if !crate::browse::safe_to_ask(&url) || url.fragment().is_some() {
        return Err(format!(
            "{FOLDER_SETTINGS}: page needs a plain https address"
        ));
    }
    Ok(Some(url.into()))
}

pub fn share_clip(clip: &SignedClip, folder: &Path) -> Result<SharedClip, String> {
    let address = KnotAddress::parse(&clip.address).map_err(|error| error.to_string())?;
    let bytes = pack_clip(std::slice::from_ref(&clip.operation), &clip.payload)
        .map_err(|error| error.to_string())?;
    write_shared(address, bytes, folder, None)
}

/// Signs a copy of `clip` that only `people` can open.
pub fn share_clip_for(
    signing: &ClipSigning,
    clip: &SignedClip,
    people: &ForPeople,
    folder: &Path,
    created_ms: u64,
) -> Result<SharedClip, String> {
    let payload = ClipPayloadV1::decode(&clip.payload).map_err(|error| error.to_string())?;
    let (publisher, edition, operation, content) = signing.sign_made(|author| {
        let content = name_clip(author, &people.readers, &payload, SHARING_TOOL, created_ms)
            .map_err(|error| error.to_string())?;
        Ok((content.body.clone(), content))
    })?;
    let bytes = pack_named_clip(&[operation], &content).map_err(|error| error.to_string())?;
    write_shared(clip_address(publisher, edition), bytes, folder, Some(people))
}

pub(super) fn write_shared(
    address: KnotAddress,
    bytes: Vec<u8>,
    folder: &Path,
    people: Option<&ForPeople>,
) -> Result<SharedClip, String> {
    match people {
        Some(people) => open_shared_as(&address, &bytes, &people.own, None),
        None => open_shared(&address, &bytes, None),
    }
    .map_err(|error| error.to_string())?;
    let link = ClipLink {
        address,
        page: page_in(folder)?,
    };
    let file = folder.join(link.file_name().ok_or("the link names no edition")?);
    std::fs::write(&file, bytes).map_err(|error| error.to_string())?;
    Ok(SharedClip {
        file,
        link: link.to_string(),
    })
}
