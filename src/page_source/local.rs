use std::io::Read;

use super::{Copy, Source};
use crate::page_text;

pub(crate) struct Local {
    content_type: Option<String>,
    bytes: Vec<u8>,
    whole: usize,
}

impl Local {
    pub(crate) fn source<'a>(&'a self, address: &'a str) -> Source<'a> {
        Source {
            address,
            content_type: self.content_type.as_deref(),
            bytes: &self.bytes,
            whole: self.whole,
            fetched_at_ms: None,
            copy: Copy::Local,
            encoding: None,
        }
    }
}

fn scheme(address: &str) -> Option<String> {
    let (scheme, _) = address.split_once(':')?;
    Some(scheme.to_ascii_lowercase())
}

pub(crate) fn is_local(address: &str) -> bool {
    matches!(scheme(address).as_deref(), Some("file" | "data"))
}

pub(crate) fn local(address: &str, most: usize) -> Option<Result<Local, String>> {
    match scheme(address)?.as_str() {
        "file" => Some(file(address, most)),
        "data" => Some(data(address)),
        _ => None,
    }
}

fn file(address: &str, most: usize) -> Result<Local, String> {
    let path = url::Url::parse(address)
        .ok()
        .and_then(|address| address.to_file_path().ok())
        .ok_or("The address does not name a file on this computer.")?;
    let unreadable = |error: std::io::Error| format!("The file could not be read: {error}.");
    let file = std::fs::File::open(&path).map_err(|error| {
        if path.is_dir() {
            "This is a folder, so it has no source to show.".to_owned()
        } else {
            unreadable(error)
        }
    })?;
    let facts = file.metadata().map_err(unreadable)?;
    if facts.is_dir() {
        return Err("This is a folder, so it has no source to show.".into());
    }
    let mut bytes = Vec::new();
    file.take(most as u64)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    let whole = usize::try_from(facts.len())
        .unwrap_or(usize::MAX)
        .max(bytes.len());
    let content_type = Some(crate::shell::smolweb_file_mime(&path))
        .filter(|media| *media != "application/octet-stream")
        .map(str::to_owned);
    Ok(Local {
        content_type,
        bytes,
        whole,
    })
}

fn data(address: &str) -> Result<Local, String> {
    let bytes = mere_document_lanes::ResourceFetcher::fetch(&genet_documents::LocalFetcher, address)
        .ok_or("The address could not be read.")?;
    let head = address
        .split_once(':')
        .and_then(|(_, rest)| rest.split_once(','))
        .map_or("", |(head, _)| head)
        .trim();
    let kind = head
        .rsplit_once(';')
        .filter(|(_, last)| last.trim().eq_ignore_ascii_case("base64"))
        .map_or(head, |(kind, _)| kind.trim());
    let content_type = if page_text::media_type(Some(kind)).is_empty() {
        format!("text/plain{}", if kind.is_empty() { ";charset=US-ASCII" } else { kind })
    } else {
        kind.to_owned()
    };
    Ok(Local {
        content_type: Some(content_type),
        whole: bytes.len(),
        bytes,
    })
}
