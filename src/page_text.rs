use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use genet_scripted_dom::form_encoding::{Encoding, UTF_8};
use genet_scripted_dom::html_encoding::{
    DecodedHtmlDocument, DocumentEncoding, EncodingConfidence, HtmlDecodeOptions,
    decode_html_document,
};
use genet_scripted_dom::html_source::{MappedHtmlDocument, decode_html_document_with_map};

const GUESS_WINDOW: usize = 1 << 20;
const META_WINDOW: usize = 1024;

pub(crate) fn media_type(content_type: Option<&str>) -> String {
    content_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

pub(crate) fn is_markup(media: &str) -> bool {
    matches!(media, "text/html" | "text/xml" | "application/xml") || media.ends_with("+xml")
}

pub(crate) fn is_json(media: &str) -> bool {
    matches!(media, "application/json" | "text/json") || media.ends_with("+json")
}

pub(crate) fn is_script(media: &str) -> bool {
    let Some((kind, name)) = media.split_once('/') else {
        return false;
    };
    matches!(kind, "text" | "application")
        && matches!(
            name.strip_prefix("x-").unwrap_or(name),
            "javascript" | "ecmascript" | "jscript" | "livescript"
        )
}

pub(crate) fn is_text(media: &str) -> bool {
    media.is_empty()
        || media.starts_with("text/")
        || media == "application/gopher-menu"
        || is_markup(media)
        || is_json(media)
        || is_script(media)
}

fn holds_markup(bytes: &[u8], media: &str) -> bool {
    is_markup(media) || (media.is_empty() && bytes.trim_ascii_start().starts_with(b"<"))
}

fn declared(content_type: Option<&str>) -> Option<&'static Encoding> {
    let named = decode_html_document(&[], content_type, HtmlDecodeOptions::default()).encoding;
    (named.confidence == EncodingConfidence::Certain).then_some(named.encoding)
}

fn guess(bytes: &[u8], address: &str) -> &'static Encoding {
    let Err(error) = std::str::from_utf8(bytes) else {
        return UTF_8;
    };
    let at = error.valid_up_to();
    let window = at.saturating_sub(GUESS_WINDOW)..bytes.len().min(at + GUESS_WINDOW);
    let host = url::Url::parse(address)
        .ok()
        .and_then(|address| address.domain().map(str::to_owned));
    let country = host
        .as_deref()
        .and_then(|host| host.trim_end_matches('.').rsplit('.').next())
        .filter(|label| !label.is_empty() && label.is_ascii());
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Allow);
    detector.feed(&bytes[window], true);
    detector.guess(country.map(str::as_bytes), Utf8Detection::Deny)
}

fn options(
    bytes: &[u8],
    content_type: Option<&str>,
    address: &str,
    chosen: Option<&'static Encoding>,
) -> HtmlDecodeOptions {
    let media = media_type(content_type);
    let fallback = guess(bytes, address);
    let override_encoding = chosen.or_else(|| {
        (!holds_markup(bytes, &media)).then(|| {
            if is_json(&media) {
                UTF_8
            } else {
                declared(content_type).unwrap_or(fallback)
            }
        })
    });
    HtmlDecodeOptions {
        fallback,
        override_encoding,
        same_origin_parent_encoding: None,
    }
}

pub(crate) fn encoding(
    bytes: &[u8],
    content_type: Option<&str>,
    address: &str,
    chosen: Option<&'static Encoding>,
) -> DocumentEncoding {
    decode_html_document(
        &bytes[..bytes.len().min(META_WINDOW)],
        content_type,
        options(bytes, content_type, address, chosen),
    )
    .encoding
}

pub(crate) fn guessed(
    bytes: &[u8],
    content_type: Option<&str>,
    chosen: Option<&'static Encoding>,
) -> bool {
    let media = media_type(content_type);
    if chosen.is_some()
        || is_json(&media)
        || Encoding::for_bom(bytes).is_some()
        || declared(content_type).is_some()
    {
        return false;
    }
    let found = |fallback| {
        let options = HtmlDecodeOptions {
            fallback,
            override_encoding: None,
            same_origin_parent_encoding: None,
        };
        decode_html_document(&bytes[..bytes.len().min(META_WINDOW)], content_type, options)
            .encoding
            .encoding
    };
    let other = Encoding::for_label(b"windows-1252").unwrap_or(UTF_8);
    !holds_markup(bytes, &media) || found(UTF_8) != found(other)
}

pub(crate) fn decode(
    bytes: &[u8],
    content_type: Option<&str>,
    address: &str,
    chosen: Option<&'static Encoding>,
) -> DecodedHtmlDocument {
    decode_html_document(
        bytes,
        content_type,
        options(bytes, content_type, address, chosen),
    )
}

pub(crate) fn decode_with_map(
    bytes: &[u8],
    content_type: Option<&str>,
    address: &str,
    chosen: Option<&'static Encoding>,
) -> MappedHtmlDocument {
    decode_html_document_with_map(
        bytes,
        content_type,
        options(bytes, content_type, address, chosen),
    )
}

#[cfg(test)]
#[path = "page_text/tests.rs"]
mod tests;
