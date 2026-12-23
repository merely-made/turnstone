use std::ops::Range;
use std::rc::Rc;
use std::sync::LazyLock;

use genet_scripted_dom::form_encoding::Encoding;
use genet_scripted_dom::html_authoring::{SourceFileKey, parse_script_free_html};
use illume::{InjectionRegistry, SyntaxKind};
use source_splice::{PieceOrigin, PieceRole};
use url::Url;

use super::Source;
use super::write::Mark;
use crate::page_text;

static LEXERS: LazyLock<InjectionRegistry> = LazyLock::new(illume::default_pack);

const ADDRESS_ATTRIBUTES: [&str; 9] = [
    "href",
    "src",
    "action",
    "formaction",
    "poster",
    "cite",
    "data",
    "manifest",
    "xlink:href",
];

pub(super) fn marks(
    source: &Source<'_>,
    encoding: &'static Encoding,
    text: &str,
    coloured_kib: usize,
) -> Vec<Mark> {
    let limit = coloured_kib.saturating_mul(1024);
    let media = page_text::media_type(source.content_type);
    if page_text::is_markup(&media)
        || (media.is_empty() && text.trim_ascii_start().starts_with('<'))
    {
        return markup(source, encoding, text, limit);
    }
    let mut marks = Vec::new();
    if let Some(language) = language(&media, source.address) {
        lexed(&language, text, 0..text.floor_char_boundary(limit), &mut marks);
    }
    marks
}

fn language(media: &str, address: &str) -> Option<String> {
    let named = if page_text::is_json(media) {
        "json"
    } else if page_text::is_script(media) {
        "js"
    } else if media == "text/css" {
        "css"
    } else {
        media
            .split_once('/')
            .map_or("", |(_, name)| name.strip_prefix("x-").unwrap_or(name))
    };
    if LEXERS.has(named) {
        return Some(named.to_owned());
    }
    let address = Url::parse(address).ok()?;
    let (_, extension) = address.path().rsplit_once('.')?;
    LEXERS.has(extension).then(|| extension.to_owned())
}

fn script_language(kind: &str) -> Option<&'static str> {
    match kind {
        "" | "module" => Some("js"),
        "importmap" | "speculationrules" => Some("json"),
        media if page_text::is_script(media) => Some("js"),
        media if page_text::is_json(media) => Some("json"),
        _ => None,
    }
}

fn address(base: Option<&Url>, value: &str) -> Option<String> {
    let value = value.trim().replace("&amp;", "&");
    if value.is_empty() || value.starts_with('#') {
        return None;
    }
    let address = match base {
        Some(base) => base.join(&value).ok()?,
        None => Url::parse(&value).ok()?,
    };
    crate::browse::is_fetchable(address.as_str()).then(|| address.into())
}

fn lexed(language: &str, text: &str, range: Range<usize>, marks: &mut Vec<Mark>) {
    let Some(spans) = LEXERS.lex_at(language, &text[range.clone()], range.start) else {
        return;
    };
    let json = language == "json";
    for span in spans {
        let mut link = None;
        let class = match span.kind {
            SyntaxKind::Keyword => "k",
            SyntaxKind::Number => "n",
            SyntaxKind::Comment => "c",
            SyntaxKind::Type | SyntaxKind::Function => "t",
            SyntaxKind::StringLit if json => {
                if text[span.range.end..range.end].trim_ascii_start().starts_with(':') {
                    "a"
                } else {
                    let value = text[span.range.clone()].trim_matches('"').replace("\\/", "/");
                    link = value
                        .contains("://")
                        .then(|| address(None, &value))
                        .flatten();
                    "s"
                }
            },
            SyntaxKind::StringLit => "s",
            _ => continue,
        };
        marks.push(Mark {
            range: span.range,
            class,
            link,
        });
    }
}

fn raw_text(tag: &str, kind: &str, text: &str, range: Range<usize>, marks: &mut Vec<Mark>) {
    let language = match tag {
        "style" => Some("css"),
        "script" => script_language(kind),
        _ => None,
    };
    if let Some(language) = language {
        lexed(language, text, range, marks);
    }
}

fn markup(
    source: &Source<'_>,
    encoding: &'static Encoding,
    text: &str,
    limit: usize,
) -> Vec<Mark> {
    let bytes = &source.bytes[..source.bytes.len().min(limit)];
    let decoded = Rc::new(page_text::decode_with_map(
        bytes,
        source.content_type,
        source.address,
        Some(encoding),
    ));
    let parsed = parse_script_free_html(Rc::clone(&decoded));
    let mut marks = Vec::new();
    let Some(pieces) = parsed.piece_ledger(SourceFileKey(0), &decoded, bytes.len()) else {
        return marks;
    };
    let mut base = Url::parse(source.address).ok();
    let mut based = false;
    let (mut tag, mut attribute, mut kind) = (String::new(), String::new(), String::new());
    let mut raw: Option<Range<usize>> = None;
    for piece in pieces {
        let PieceOrigin::Source { bytes, .. } = &piece.origin else {
            continue;
        };
        let (Some(start), Some(end)) = (
            decoded.decoded_offset(bytes.start),
            decoded.decoded_offset(bytes.end),
        ) else {
            continue;
        };
        let Some(part) = text.get(start..end) else {
            break;
        };
        let mut link = None;
        let class = match piece.role {
            PieceRole::HtmlDoctype | PieceRole::HtmlComment => "c",
            PieceRole::HtmlCharRef => "e",
            PieceRole::HtmlStartTagName => {
                tag = part.to_ascii_lowercase();
                attribute.clear();
                kind.clear();
                "t"
            },
            PieceRole::HtmlEndTagName => {
                if let Some(range) = raw.take() {
                    raw_text(&tag, &kind, text, range, &mut marks);
                }
                tag.clear();
                "t"
            },
            PieceRole::HtmlAttrName => {
                attribute = part.to_ascii_lowercase();
                "a"
            },
            PieceRole::HtmlAttrValue { .. } => {
                let value = part.trim_matches(['"', '\'']);
                if tag == "script" && attribute == "type" {
                    kind = value.trim().to_ascii_lowercase();
                }
                if ADDRESS_ATTRIBUTES.contains(&attribute.as_str()) {
                    link = address(base.as_ref(), value);
                    if tag == "base" && attribute == "href" && !based {
                        based = true;
                        base = link.as_deref().and_then(|link| Url::parse(link).ok()).or(base);
                    }
                }
                "s"
            },
            PieceRole::HtmlRawText | PieceRole::ScriptBody => {
                let start = raw.map_or(start, |held| held.start);
                raw = Some(start..end);
                continue;
            },
            _ => continue,
        };
        marks.push(Mark {
            range: start..end,
            class,
            link,
        });
    }
    if let Some(range) = raw {
        raw_text(&tag, &kind, text, range, &mut marks);
    }
    marks
}
