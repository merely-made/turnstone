use std::path::{Path, PathBuf};

use gemot_site::address::KnotAddress;
use gemot_site::clip_file::{ClipLink, open_clip_file, pack_clip};
use serde::Deserialize;

use super::{ClipSigning, SignedClip};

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
    if url.scheme() != "https" || url.fragment().is_some() || !url.username().is_empty() {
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
    open_clip_file(&address, &bytes, None).map_err(|error| error.to_string())?;
    let link = ClipLink {
        address,
        page: page_in(folder)?,
    };
    let file = folder.join(link.file_name().ok_or("the clip names no edition")?);
    std::fs::write(&file, bytes).map_err(|error| error.to_string())?;
    Ok(SharedClip {
        file,
        link: link.to_string(),
    })
}
