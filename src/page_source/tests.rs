use super::*;

fn source<'a>(content_type: &'a str, body: &'a str) -> Source<'a> {
    Source {
        address: "https://example.test/dir/page.html#part",
        content_type: Some(content_type),
        bytes: body.as_bytes(),
        whole: body.len(),
        fetched_at_ms: None,
        copy: Copy::Page,
        encoding: None,
    }
}

fn html(content_type: &str, body: &str) -> String {
    document(&source(content_type, body), &SourceView::default())
}

fn code(page: &str) -> &str {
    page.split_once("<main").unwrap().1.split_once('>').unwrap().1
}

fn text(page: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for part in code(page).split_inclusive("</div>") {
        for character in part.chars() {
            match character {
                '<' => tag = true,
                '>' => tag = false,
                other if !tag => out.push(other),
                _ => {},
            }
        }
        if part.ends_with("</div>") {
            out.push('\n');
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

const PAGE: &str = "<!doctype html>\n<base href=\"/other/\">\n<!-- a\n\n   b -->\n\
<link rel=stylesheet href='site.css?a=1&amp;b=2'>\n<style>a { color: #fff }</style>\n\
<script>const x = \"</b>\"; // hi\n</script>\n<p class=\"it's\">Don't &amp; won't</p>\n";

#[test]
fn every_character_of_the_source_is_shown_once() {
    assert_eq!(text(&html("text/html", PAGE)), PAGE);
    let odd = "<p>\u{0}<b title=\"<x>\">caf\u{e9}\u{1f44d}</b\n\n>\ttail";
    assert_eq!(
        text(&html("text/html", odd)),
        format!("{}\n", odd.replace('\0', "\u{fffd}"))
    );
    assert_eq!(text(&html("text/plain", "a\r\nb\r\n")), "a\nb\n");
    assert_eq!(text(&html("text/plain", "")), "");
}

#[test]
fn markup_is_marked_by_what_the_parser_saw() {
    let page = html("text/html", PAGE);
    let code = code(&page);
    for expected in [
        "<span class=c>&lt;!doctype html&gt;</span>",
        "<span class=t>link</span>",
        "<span class=a>rel</span>",
        "<span class=n>#fff</span>",
        "<span class=k>const</span>",
        "<span class=s>&quot;&lt;/b&gt;&quot;</span>",
        "<span class=c>// hi</span>",
        "<span class=e>&amp;amp;</span>",
    ] {
        assert!(code.contains(expected), "{expected} is missing from {code}");
    }
    assert!(!code.contains("<span class=s>'t"), "prose is not a string");
    let cut = html("text/html", "<script>if (a < b) { // more");
    assert!(self::code(&cut).contains("<span class=c>// more</span>"));
}

#[test]
fn addresses_in_attributes_open_the_file_they_name() {
    let page = html("text/html", PAGE);
    assert!(page.contains("href=\"https://example.test/other/site.css?a=1&amp;b=2\""));
    let unsafe_page = html("text/html", "<a href=\"javascript:alert(1)\">x</a><a href=#y>y</a>");
    assert!(!code(&unsafe_page).contains("<a "));
}

#[test]
fn json_names_and_addresses_are_told_apart() {
    let page = html(
        "application/json",
        "{\"name\": \"https:\\/\\/example.org\\/a\", \"n\": 4}",
    );
    let code = code(&page);
    assert!(code.contains("<span class=a>&quot;name&quot;</span>"));
    assert!(code.contains("<a href=\"https://example.org/a\">"));
    assert!(code.contains("<span class=n>4</span>"));
}

#[test]
fn the_page_cannot_run_or_load_anything_from_its_source() {
    let hostile = "</div></main><script>bad()</script><img src=x onerror=bad()>";
    let page = html("text/plain", hostile);
    assert!(!page.contains("<script") && !page.contains("<img"));
    assert_eq!(text(&page), format!("{hostile}\n"));
    for address in [
        "https://example.test/</title><script>bad()</script>",
        "https://example.test/%3C%2Ftitle%3E%3Cscript%3Ebad()",
        "data:text/plain,</title><script>bad()</script>",
    ] {
        let source = Source {
            address,
            ..source("text/plain", "")
        };
        assert!(!document(&source, &SourceView::default()).contains("<script"));
    }
}

#[test]
fn a_long_source_says_how_much_of_it_is_shown() {
    let body = "\u{e9}".repeat(3000);
    let view = SourceView {
        shown_kib: 1,
        ..Default::default()
    };
    let page = document(&source("text/plain", &body), &view);
    assert!(page.contains("Only the first 1.0 KiB are shown."));
    assert_eq!(text(&page).trim_end(), "\u{e9}".repeat(512));
    assert!(!page.contains('\u{fffd}'));
}

#[test]
fn a_source_page_is_titled_by_its_file_name_or_its_address() {
    for (address, title) in [
        ("https://example.test/data/field%20notes.json?page=2#top", "field notes.json"),
        ("https://example.test/", "https://example.test/"),
        ("https://example.test/data/", "https://example.test/data/"),
        ("data:application/json,{}", "data:application/json,{}"),
    ] {
        let source = Source {
            address,
            ..source("application/json", "{}")
        };
        let page = document(&source, &SourceView::default());
        assert!(page.contains(&format!("<title>{title}</title>")), "{address}");
    }
}

#[test]
fn the_header_names_the_encoding_and_whether_it_was_a_guess() {
    assert!(html("text/html;charset=utf-8", "x").contains("<dd>UTF-8</dd>"));
    assert!(html("text/html", "x").contains("<dd>UTF-8 (guessed)</dd>"));
    assert!(html("text/html", "<meta charset=utf-8>x").contains("<dd>UTF-8</dd>"));
}

#[test]
fn a_file_is_read_only_as_far_as_it_is_shown() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a b.json");
    std::fs::write(&path, format!("[{}1]", "1,".repeat(2000))).unwrap();
    let address = url::Url::from_file_path(&path).unwrap();
    assert!(is_local(address.as_str()));
    let held = local(address.as_str(), 1024).unwrap().unwrap();
    let source = held.source(address.as_str());
    assert_eq!((source.bytes.len(), source.whole), (1024, 4003));
    assert_eq!(source.content_type, Some("application/json"));
    let view = SourceView {
        shown_kib: 1,
        ..Default::default()
    };
    let page = document(&source, &view);
    assert!(page.contains("Only the first 1.0 KiB are shown."));
    assert!(page.contains("<dd>3.9 KiB</dd>"));

    let engine = SourceSessionEngine(SourceView::default());
    assert!(engine.spawn(&SessionSpawnRequest::new(address.as_str())).is_ok());
    let missing = url::Url::from_file_path(folder.path().join("gone.json")).unwrap();
    assert!(local(missing.as_str(), 1024).unwrap().is_err());
    let itself = url::Url::from_directory_path(folder.path()).unwrap();
    assert_eq!(
        local(itself.as_str(), 1024).unwrap().err().as_deref(),
        Some("This is a folder, so it has no source to show.")
    );
}

#[test]
fn a_data_address_carries_its_own_type() {
    for (address, content_type, body) in [
        ("data:text/html;charset=utf-8,<b>x</b>", "text/html;charset=utf-8", "<b>x</b>"),
        ("data:application/json;base64,eyJhIjoxfQ==", "application/json", "{\"a\":1}"),
        ("data:,plain", "text/plain;charset=US-ASCII", "plain"),
        ("data:;charset=utf-8,plain", "text/plain;charset=utf-8", "plain"),
    ] {
        let held = local(address, 1024).unwrap().unwrap();
        let source = held.source(address);
        assert_eq!(source.content_type, Some(content_type), "{address}");
        assert_eq!(source.bytes, body.as_bytes(), "{address}");
    }
    assert!(!is_local("https://example.test/"));
    assert!(local("https://example.test/", 1024).is_none());
}

#[test]
fn the_engine_opens_a_source_page_from_the_bytes_it_is_given() {
    let engine = SourceSessionEngine(SourceView::default());
    let request = SessionSpawnRequest::new("https://example.test/a.json")
        .with_viewport(400, 300)
        .with_body("{\"a\": 1}")
        .with_content_type("application/json");
    let mut session = engine.spawn(&request).unwrap();
    session.frame(400, 300);
    let report = session.inspect().unwrap();
    assert_eq!(report.title.as_deref(), Some("a.json"));
    assert!(
        engine
            .spawn(&SessionSpawnRequest::new("https://example.test/"))
            .is_err()
    );
}
