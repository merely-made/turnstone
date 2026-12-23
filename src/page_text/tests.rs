use super::*;
use genet_scripted_dom::form_encoding::Encoding;

fn encoded(label: &str, text: &str) -> Vec<u8> {
    let encoding = Encoding::for_label(label.as_bytes()).unwrap();
    let (bytes, _, lost) = encoding.encode(text);
    assert!(!lost, "{label} cannot hold the sample");
    bytes.into_owned()
}

fn read(bytes: &[u8], content_type: Option<&str>) -> DecodedHtmlDocument {
    decode(bytes, content_type, "https://example.test/", None)
}

#[test]
fn a_page_is_read_in_the_encoding_its_server_or_its_markup_names() {
    let text = "Příliš žluťoučký kůň";
    let page = format!("<!doctype html><title>{text}</title>");
    let named = format!("<!doctype html><meta charset=windows-1250><title>{text}</title>");
    let header = read(
        &encoded("windows-1250", &page),
        Some("text/html; charset=windows-1250"),
    );
    assert_eq!(header.source, page);
    assert_eq!(header.encoding.confidence, EncodingConfidence::Certain);
    let meta = read(&encoded("windows-1250", &named), Some("text/html"));
    assert_eq!(meta.source, named);
    assert_eq!(meta.encoding.encoding.name(), "windows-1250");
}

#[test]
fn a_page_that_names_no_encoding_is_guessed_from_its_letters() {
    let page = "<!doctype html><title>Привет</title><p>Съешь же ещё этих мягких французских \
                булок, да выпей чаю. Широкая электрификация южных губерний даст мощный толчок.";
    let read = read(&encoded("windows-1251", page), Some("text/html"));
    assert_eq!(read.source, page);
    assert_eq!(read.encoding.encoding.name(), "windows-1251");
    assert_eq!(read.encoding.confidence, EncodingConfidence::Tentative);
}

#[test]
fn an_encoding_is_a_guess_only_when_nothing_names_it() {
    let latin = Encoding::for_label(b"iso-8859-2");
    for (bytes, content_type, chosen, expected) in [
        (&b"<p>x"[..], Some("text/html"), None, true),
        (b"plain", Some("text/plain"), None, true),
        (b"<p>x", None, None, true),
        (b"<meta charset=utf-8><p>x", Some("text/html"), None, false),
        (b"<meta charset=windows-1252><p>x", Some("text/html"), None, false),
        (b"<p>x", Some("text/html; charset=utf-8"), None, false),
        (b"\xef\xbb\xbf<p>x", Some("text/html"), None, false),
        (b"{}", Some("application/json"), None, false),
        (b"<p>x", Some("text/html"), latin, false),
    ] {
        let sample = String::from_utf8_lossy(bytes);
        assert_eq!(guessed(bytes, content_type, chosen), expected, "{sample} {content_type:?}");
    }
}

#[test]
fn unmarked_utf8_stays_utf8() {
    let page = "<!doctype html><title>Žluťoučký 日本語</title>";
    let read = read(page.as_bytes(), Some("text/html"));
    assert_eq!(read.source, page);
    assert_eq!(read.encoding.encoding, UTF_8);
}

#[test]
fn plain_text_follows_its_header_and_ignores_markup_inside_it() {
    let text = "how to write <meta charset=shift_jis> in caf\u{e9}s";
    let named = read(
        &encoded("windows-1252", text),
        Some("text/plain; charset=iso-8859-1"),
    );
    assert_eq!(named.source, text);
    let unnamed = read(text.as_bytes(), Some("text/plain"));
    assert_eq!(unnamed.source, text);
    assert_eq!(unnamed.encoding.encoding, UTF_8);
}

#[test]
fn json_is_utf8_whatever_its_header_says() {
    let text = "{\"name\":\"Žluť\"}";
    let read = read(
        text.as_bytes(),
        Some("application/json; charset=iso-8859-1"),
    );
    assert_eq!(read.source, text);
}

#[test]
fn a_reader_can_choose_the_encoding() {
    let page = "<!doctype html><meta charset=utf-8><title>日本語のページ</title>";
    let bytes = encoded("euc-jp", page);
    let chosen = Encoding::for_label(b"euc-jp");
    let read = decode(&bytes, Some("text/html"), "https://example.test/", chosen);
    assert_eq!(read.source, page);
}

#[test]
fn media_types_are_sorted_by_what_can_be_read_as_text() {
    for media in [
        "text/html",
        "text/css",
        "application/xhtml+xml",
        "application/problem+json",
        "application/javascript",
        "text/x-javascript",
        "",
    ] {
        assert!(is_text(media), "{media}");
    }
    for media in ["image/png", "application/pdf", "application/octet-stream"] {
        assert!(!is_text(media), "{media}");
    }
    assert_eq!(media_type(Some(" Text/HTML ; charset=x")), "text/html");
}
