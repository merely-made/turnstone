use serde::{Deserialize, Serialize};

pub const ENGINE_ID: &str = "turnstone.saved-source";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Key {
    pub session: crate::panes::SessionId,
    pub graph: crate::panes::GraphId,
    pub node: uuid::Uuid,
    pub annotation_manifest: String,
}

impl Key {
    pub fn is_sealed(&self) -> bool {
        self.annotation_manifest.starts_with("sealed-v1:")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptSource {
    pub key: Key,
    pub request: uuid::Uuid,
    pub capture_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    pub key: Key,
    pub occurrence: usize,
    pub title: String,
    pub url: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    #[serde(skip)]
    pub(crate) edition: Option<std::sync::Arc<crate::peer_edition::Replay>>,
    pub title: String,
    pub origin: String,
    pub captured_at_ms: u64,
    pub text: String,
    pub text_hash: String,
    pub raw_manifest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub admission: Admission,
    pub content: Option<Content>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Selector {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub key: Key,
    pub text_hash: String,
    pub selector: Option<Selector>,
}

pub fn clip(content: &Content, target: &Target) -> Result<inker::DocumentClip, String> {
    let quote = validate_selector(content, target)?
        .ok_or("Choose an exact saved passage before clipping to a research note.")?;
    let selector = target
        .selector
        .as_ref()
        .ok_or("The saved passage has no range.")?;
    let mut whole = target.clone();
    whole.selector = None;
    Ok(inker::DocumentClip {
        source_url: address(target)?,
        title: Some(content.title.clone()),
        text: quote,
        selector: Some(
            serde_json::json!({
                "type":"text-position", "start":selector.start, "end":selector.end
            })
            .to_string(),
        ),
        links: Vec::new(),
        artifacts: vec![inker::DocumentClipArtifact {
            role: inker::DocumentClipArtifactRole::ObservedRepresentation,
            media_type: "text/plain; charset=utf-8; profile=saved-source".into(),
            canonical_uri: address(&whole)?,
            bytes: content.text.as_bytes().to_vec(),
        }],
    })
}

pub fn validate_selector(content: &Content, target: &Target) -> Result<Option<String>, String> {
    let actual = eidetic::Hash::of(content.text.as_bytes()).to_string();
    if actual != content.text_hash || target.text_hash != content.text_hash {
        return Err("saved source text version does not match the selected target".into());
    }
    let Some(selector) = target.selector.as_ref() else {
        return Ok(None);
    };
    let chars: Vec<char> = content.text.chars().collect();
    if selector.start >= selector.end || selector.end > chars.len() {
        return Err("saved source selector is outside the retained text".into());
    }
    Ok(Some(chars[selector.start..selector.end].iter().collect()))
}

pub fn address(target: &Target) -> Result<String, String> {
    let (kind, annotation_id) = match target.key.annotation_manifest.strip_prefix("sealed-v1:") {
        Some(id) => ("sealed-v1/", id),
        None => ("", target.key.annotation_manifest.as_str()),
    };
    let annotation = eidetic::Hash::parse(annotation_id)
        .map_err(|_| "saved source annotation identity is malformed")?;
    if annotation.func() != eidetic::Hash::of(b"").func() {
        return Err("saved source annotation identity must use BLAKE3".into());
    }
    let text_hash = eidetic::Hash::parse(&target.text_hash)
        .map_err(|_| "saved source text hash is malformed")?;
    if text_hash.func() != eidetic::Hash::of(b"").func() {
        return Err("saved source text hash must use BLAKE3".into());
    }
    let base = format!(
        "mere://saved-source/{kind}{}/{}/{}/{}/{}",
        target.key.session.0,
        target.key.graph.0,
        target.key.node,
        annotation.to_hex(),
        text_hash.to_hex(),
    );
    match target.selector.as_ref() {
        Some(selector) if selector.start < selector.end => Ok(format!(
            "{base}?start={}&end={}",
            selector.start, selector.end
        )),
        Some(_) => Err("saved source selector must be a nonempty half-open range".into()),
        None => Ok(base),
    }
}

pub fn parse_address(value: &str) -> Result<Option<Target>, String> {
    if !value.starts_with("mere://saved-source") {
        return Ok(None);
    }
    let url = url::Url::parse(value).map_err(|_| "saved source address is malformed")?;
    if url.scheme() != "mere" || url.host_str() != Some("saved-source") {
        return Ok(None);
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
    {
        return Err("saved source address has an unsupported authority or fragment".into());
    }
    let parts: Vec<_> = url
        .path_segments()
        .ok_or("saved source address has no path")?
        .collect();
    let (sealed, parts) = if parts.len() == 6 && parts[0] == "sealed-v1" {
        (true, &parts[1..])
    } else if parts.len() == 5 {
        (false, parts.as_slice())
    } else {
        return Err("saved source address has the wrong path shape".into());
    };
    let session = uuid::Uuid::parse_str(parts[0]).map_err(|_| "invalid saved session id")?;
    let graph = uuid::Uuid::parse_str(parts[1]).map_err(|_| "invalid saved graph id")?;
    let node = uuid::Uuid::parse_str(parts[2]).map_err(|_| "invalid saved node id")?;
    let annotation = parse_hex_hash(parts[3])?;
    let text_hash = parse_hex_hash(parts[4])?;
    let selector = match url.query() {
        None => None,
        Some(_) => {
            let mut start = None;
            let mut end = None;
            for (name, value) in url.query_pairs() {
                let parsed = value
                    .parse::<usize>()
                    .map_err(|_| "saved source selector is not an integer")?;
                match name.as_ref() {
                    "start" if start.is_none() => start = Some(parsed),
                    "end" if end.is_none() => end = Some(parsed),
                    _ => {
                        return Err(
                            "saved source address has unknown or duplicate parameters".into()
                        );
                    },
                }
            }
            let selector = Selector {
                start: start.ok_or("saved source selector is missing start")?,
                end: end.ok_or("saved source selector is missing end")?,
            };
            if selector.start >= selector.end {
                return Err("saved source selector must be a nonempty half-open range".into());
            }
            Some(selector)
        },
    };
    let target = Target {
        key: Key {
            session: crate::panes::SessionId(session),
            graph: crate::panes::GraphId(graph),
            node,
            annotation_manifest: if sealed {
                format!("sealed-v1:{annotation}")
            } else {
                annotation.to_string()
            },
        },
        text_hash: text_hash.to_string(),
        selector,
    };
    if address(&target)? != value {
        return Err("saved source address is not canonical".into());
    }
    Ok(Some(target))
}

fn parse_hex_hash(hex: &str) -> Result<eidetic::Hash, String> {
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("saved source address contains a noncanonical hash".into());
    }
    eidetic::Hash::parse(&format!("blake3:{hex}"))
        .map_err(|_| "saved source hash is malformed".into())
}

const DISPLAY_BLOCK_BYTES: usize = 4096;
fn display_parts(mut text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    while !text.is_empty() {
        let mut end = text.len().min(DISPLAY_BLOCK_BYTES);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if end < text.len() {
            if let Some((boundary, whitespace)) = text[..end]
                .char_indices()
                .rfind(|(_, ch)| ch.is_whitespace())
                && boundary > 0
            {
                end = boundary + whitespace.len_utf8();
            }
        }
        let (part, rest) = text.split_at(end);
        parts.push(part);
        text = rest;
    }
    parts
}

fn version_label(manifest: &str) -> &str {
    let id = manifest.strip_prefix("sealed-v1:").unwrap_or(manifest);
    let id = id.strip_prefix("blake3:").unwrap_or(id);
    id.char_indices().nth(12).map_or(id, |(end, _)| &id[..end])
}

pub fn document(content: &Content, target: &Target) -> Result<inker::EngineDocument, String> {
    let selected = validate_selector(content, target)?;
    let internal_address = address(target)?;
    let mut blocks = Vec::new();
    blocks.push(inker::Block::Heading {
        level: 1,
        spans: vec![inker::InlineSpan::Text(content.title.clone())],
    });
    for metadata in [
        format!("Saved from {}", content.origin),
        format!("Captured {}", crate::place::utc_ms(content.captured_at_ms)),
        format!(
            "Saved version: {}",
            version_label(&target.key.annotation_manifest)
        ),
    ] {
        blocks.push(inker::Block::Paragraph {
            spans: vec![inker::InlineSpan::Text(metadata)],
        });
    }
    if let Some(quote) = selected {
        blocks.push(inker::Block::Quote {
            blocks: display_parts(&quote)
                .into_iter()
                .map(|part| inker::Block::Paragraph {
                    spans: vec![inker::InlineSpan::Strong(vec![inker::InlineSpan::Text(
                        part.to_owned(),
                    )])],
                })
                .collect(),
        });
    }
    blocks.extend(
        display_parts(&content.text)
            .into_iter()
            .map(|part| inker::Block::Paragraph {
                spans: vec![inker::InlineSpan::Text(part.to_owned())],
            }),
    );
    blocks.push(inker::Block::Paragraph {
        spans: vec![inker::InlineSpan::Link {
            url: content.origin.clone(),
            title: Some("Open original address".into()),
            spans: vec![inker::InlineSpan::Text("Open original address".into())],
            predicate: None,
        }],
    });
    Ok(inker::EngineDocument {
        address: internal_address.clone(),
        title: Some(content.title.clone()),
        content_type: "text/plain; profile=saved-source".into(),
        lang: None,
        provenance: inker::DocumentProvenance {
            source_kind: Some(ENGINE_ID.into()),
            canonical_uri: Some(internal_address),
            fetched_at: None,
            source_label: Some(content.origin.clone()),
        },
        trust: inker::DocumentTrustState::Unknown,
        diagnostics: Vec::new(),
        navigation: Default::default(),
        blocks,
    })
}

#[cfg(test)]
#[path = "saved_sources/tests.rs"]
mod tests;
