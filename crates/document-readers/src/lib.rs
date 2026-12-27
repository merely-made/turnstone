//! Readers consume bytes supplied by their owner. There is deliberately no
//! transport, application, executor, script host or resource resolver here.
pub use chirograph::document::*;
use std::io::Cursor as Input;
mod markup;
mod media;
#[cfg(not(target_arch = "wasm32"))]
pub use media::ffmpeg;
mod records;
pub use markup::observed;
mod blocks;
pub use blocks::native;
mod passage;
pub use passage::{reader_targets, reveal_in_session, session_targets};
#[cfg(test)]
mod catalog;
#[cfg(test)]
mod tests;

pub struct Source<'a> {
    pub owner: &'a str,
    pub address: &'a str,
    pub media_type: &'a str,
    pub bytes: &'a [u8],
    pub body: &'a str,
}
impl Source<'_> {
    /// Decode an already supplied response, never its URL.
    pub fn read(&self) -> Result<Reading, String> {
        let mime = self
            .media_type
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let address = self.address.split(['?', '#']).next().unwrap_or("");
        let suffix = address
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let bytes = if self.bytes.is_empty() {
            self.body.as_bytes()
        } else {
            self.bytes
        };
        // The embedding may supply only the response. Never interpret binary
        // payloads as replacement-filled text or attempt a recovery fetch.
        let body = if self.body.is_empty() {
            std::str::from_utf8(bytes).unwrap_or_default()
        } else {
            self.body
        };
        let mut hash = blake3::Hasher::new();
        hash.update(&(bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
        hash.update(body.as_bytes());
        let mut r = Reading::new(Edition::new(
            self.owner,
            self.address,
            hash.finalize().to_hex().to_string(),
            "document/1",
        ));
        let format = if bytes.starts_with(b"%PDF-") || mime == "application/pdf" {
            "pdf"
        } else if mime.starts_with("image/") && !mime.contains("svg") {
            "image"
        } else if mime.starts_with("audio/") || mime.starts_with("video/") {
            "media"
        } else if mime.contains("html") || mime.ends_with("xml") {
            "markup"
        } else if mime.contains("json") {
            "json"
        } else if mime.contains("spreadsheet") || mime.contains("ms-excel") {
            "workbook"
        } else if mime == "text/csv" {
            "csv"
        } else {
            suffix.as_str()
        };
        match format {
            "pdf" => media::pdf(&mut r, bytes)?,
            "image" | "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => {
                media::image(&mut r, bytes)?
            },
            "media" | "wav" | "mp3" | "mp4" | "m4a" | "mov" => media::tracks(&mut r, bytes)?,
            "workbook" | "xls" | "ods" | "xlsx" | "xlsb" | "xlsm" => {
                records::workbook(&mut r, bytes)?
            },
            "csv" | "tsv" => {
                records::csv(&mut r, bytes, if format == "tsv" { b'\t' } else { b',' })?
            },
            "json" | "jsonld" => records::json(&mut r, bytes)?,
            "markup" | "htm" | "html" | "svg" | "xml" | "rss" | "atom" => {
                let dom = genet_static_dom::StaticDocument::parse(body);
                markup::dom(&mut r, &dom);
            },
            _ if mime.starts_with("text/") || (!body.is_empty() && !body.contains('\0')) => {
                let mut symbols = false;
                for (n, line) in body.split_inclusive('\n').enumerate() {
                    let trimmed = line.trim();
                    let (kind, role) =
                        if matches!(format, "rs" | "py" | "js" | "ts" | "c" | "cpp" | "go") {
                            ("source.line", "code")
                        } else if trimmed.starts_with('#') {
                            ("heading", "heading")
                        } else if trimmed.starts_with("=>") {
                            ("link", "reference")
                        } else {
                            ("text.line", "passage")
                        };
                    let mut p = text(format!("line:{n}"), kind, line).role(role);
                    p.selectors.push(Selector::Native {
                        scheme: "source-line/1".into(),
                        value: (n + 1).to_string(),
                    });
                    let start = line.as_ptr() as usize - body.as_ptr() as usize;
                    p.selectors.push(Selector::Native {
                        scheme: "source-utf8/1".into(),
                        value: format!("{}:{}", start, start + line.len()),
                    });
                    if kind == "heading" || kind == "link" {
                        p.roles[0].inferred = true;
                        p.roles[0].evidence = "source-line prefix".into();
                    }
                    r.push(None, p);
                    if kind == "source.line"
                        && let Some(name) = declared_symbol(format, line)
                    {
                        let mut symbol =
                            text(format!("symbol:{n}"), "source.symbol", name).role("symbol");
                        symbol.roles[0].inferred = true;
                        symbol.roles[0].evidence = "declaration prefix, not type checked".into();
                        let start = name.as_ptr() as usize - line.as_ptr() as usize;
                        symbol.selectors.push(Selector::Native {
                            scheme: "line-utf8/1".into(),
                            value: format!("{}:{start}:{}", n + 1, start + name.len()),
                        });
                        r.push(Some(&format!("line:{n}")), symbol);
                        symbols = true;
                    }
                }
                if symbols {
                    r.limitations.push("Symbols inferred from declaration lines; macros and imports are not evaluated".into())
                }
            },
            _ => r
                .limitations
                .push(format!("No structural reader for {mime}")),
        }
        if r.parts.is_empty() {
            r.push(None, Part::new("resource", "resource", self.address));
            r.limitations.push("Whole resource only".into());
        }
        r.validate()?;
        Ok(r)
    }
}
/// A resource with several top-level parts needs a single selectable parent.
/// Keep native order, identities, and preexisting edge IDs unchanged.
pub fn with_document(mut reading: Reading) -> Reading {
    if reading.roots.len() <= 1 {
        return reading;
    }
    let mut id = "document".to_string();
    while reading.parts.iter().any(|p| p.id == id) {
        id.push('_')
    }
    let parts = std::mem::take(&mut reading.roots);
    let root =
        Part::new(&id, "document.resource", reading.edition.resource.clone()).role("document");
    reading.push(None, root);
    for part in parts {
        reading.connect(&id, &part, "contains")
    }
    reading
}
fn declared_symbol<'a>(language: &str, line: &'a str) -> Option<&'a str> {
    let mut fields = line.split_whitespace();
    let kind = fields.by_ref().find(|s| {
        !matches!(
            *s,
            "export" | "default" | "pub" | "pub(crate)" | "async" | "unsafe" | "static"
        )
    })?;
    match (language, kind) {
        ("rs", "fn" | "mod" | "enum" | "struct" | "trait" | "type" | "const")
        | ("py", "def" | "class")
        | ("ts" | "js", "function" | "class" | "interface" | "type")
        | ("go", "type" | "func")
        | ("c" | "cpp", "struct" | "class" | "enum") => {},
        _ => return None,
    }
    fields
        .next()?
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .next()
        .filter(|s| !s.is_empty())
}
fn text(id: impl Into<String>, kind: &str, value: &str) -> Part {
    let label: String = value.trim().chars().take(160).collect();
    let mut p = Part::new(id, kind, if label.is_empty() { kind } else { &label });
    if !value.is_empty() {
        p.text = Some(value.into());
        p.actions
            .extend(["clip", "copy", "keep", "insert"].map(String::from));
    }
    p
}

// Native identifiers must be unique in a reading. Repeated IDs still yield
// addressable edition-local parts, but never automatic retargeting.
fn unique_identities(r: &mut Reading) {
    let mut counts = std::collections::BTreeMap::new();
    for key in r.parts.iter().filter_map(|p| p.native_id.clone()) {
        *counts.entry(key).or_insert(0usize) += 1;
    }
    for p in &mut r.parts {
        if p.native_id.as_ref().is_some_and(|k| counts[k] != 1) {
            p.native_id = None;
        }
    }
}
