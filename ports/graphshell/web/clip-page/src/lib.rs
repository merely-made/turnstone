use gemot_site::clip_file::ClipLink;
use gemot_site::shared_link::{SharedKind, open_shared};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use wasm_bindgen::prelude::wasm_bindgen;

const SCHEMES: [&str; 4] = ["https://", "http://", "gemini://", "mailto:"];

fn plain_link(target: &str) -> bool {
    SCHEMES.iter().any(|scheme| {
        target
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

pub fn plain_html(markdown: &str) -> String {
    let mut open_links = Vec::new();
    let events =
        Parser::new_ext(markdown, Options::ENABLE_TABLES).filter_map(|event| match event {
            Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
            Event::Start(Tag::Link { ref dest_url, .. }) => {
                let keep = plain_link(dest_url);
                open_links.push(keep);
                keep.then_some(event)
            },
            Event::End(TagEnd::Link) => open_links.pop().unwrap_or(false).then_some(event),
            Event::Start(Tag::Image { .. }) => Some(Event::Text("[Image: ".into())),
            Event::End(TagEnd::Image) => Some(Event::Text("]".into())),
            Event::Start(Tag::HtmlBlock) | Event::End(TagEnd::HtmlBlock) => None,
            event => Some(event),
        });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, events);
    html
}

pub fn checked(link: &str, file: &[u8]) -> Result<serde_json::Value, String> {
    let link = ClipLink::parse(link).ok_or("This link does not name a signed clip or folder.")?;
    let opened = open_shared(&link.address, file, None).map_err(|error| {
        if error.sealed() {
            format!("{error}. If you are one of them, open the link in Turnstone.")
        } else {
            error.to_string()
        }
    })?;
    Ok(serde_json::json!({
        "address": link.address.to_string(),
        "title": opened.title,
        "source": opened.source_url,
        "source_opens": opened.source_url.as_deref().is_some_and(plain_link),
        "signed_at_ms": opened.edition.body.provenance.created_ms,
        "newer": opened.newer.is_some(),
        "html": plain_html(&opened.markdown),
    }))
}

#[wasm_bindgen]
pub fn file_name(link: &str) -> Option<String> {
    ClipLink::parse(link)?.file_name()
}

#[wasm_bindgen]
pub fn kind(link: &str) -> Option<String> {
    let link = ClipLink::parse(link)?;
    Some(SharedKind::of(&link.address).noun().into())
}

#[wasm_bindgen]
pub fn max_bytes(link: &str) -> u32 {
    ClipLink::parse(link).map_or(0, |link| {
        SharedKind::of(&link.address).max_file_bytes() as u32
    })
}

#[wasm_bindgen]
pub fn check(link: &str, file: &[u8]) -> Result<String, String> {
    checked(link, file).map(|clip| clip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_from_a_clip_cannot_run_or_fetch() {
        let html = plain_html(concat!(
            "# Hi <img src=x onerror=alert(1)>\n\n<script>alert(1)</script>\n\n",
            "[bad](javascript:alert(1)) [good](https://example.test/a) ",
            "![track](https://example.test/pixel.png)\n",
        ));
        for refused in ["<script", "<img", "javascript:"] {
            assert!(!html.contains(refused), "{refused} in {html}");
        }
        assert!(html.contains("<a href=\"https://example.test/a\">good</a>"));
        assert!(html.contains("bad") && html.contains("[Image: track]"));
    }

    #[test]
    fn a_link_without_a_clip_refuses() {
        assert!(checked("https://example.test/open.html", b"").is_err());
    }
}
