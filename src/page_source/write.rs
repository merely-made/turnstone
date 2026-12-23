use std::fmt::Write;
use std::ops::Range;

pub(super) struct Mark {
    pub range: Range<usize>,
    pub class: &'static str,
    pub link: Option<String>,
}

const STYLE: &str = "\
:root{color-scheme:light dark}\
body{margin:0;font:14px/1.5 system-ui,sans-serif}\
header{padding:12px 16px;border-bottom:1px solid #8c959f}\
h1{font-size:16px;margin:0 0 6px}\
dl{margin:0}\
dl div{display:flex}\
dt{width:80px;flex:none;color:#59636e}\
dd{margin:0;overflow-wrap:anywhere}\
header p{margin:8px 0 0}\
main{padding:8px 0;font:13px/20px ui-monospace,Consolas,Menlo,monospace;tab-size:4;\
color:#59636e}\
main div{display:list-item;list-style:decimal outside;min-height:20px;margin:0 16px 0 72px;\
white-space:pre}\
main code{font:inherit;color:canvastext}\
main.wrap div{white-space:pre-wrap;overflow-wrap:anywhere}\
main a{color:inherit;text-decoration:underline}\
.t{color:#0550ae}.a{color:#6639ba}.s{color:#116329}.c{color:#59636e}\
.e{color:#953800}.k{color:#a40e26}.n{color:#0550ae}\
@media (prefers-color-scheme:dark){\
dt,main,.c{color:#9198a1}\
.t,.n{color:#79c0ff}.a{color:#d2a8ff}.s{color:#7ee787}.e{color:#ffa657}.k{color:#ff7b72}}";

pub(super) fn size(bytes: usize) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{:.1} KiB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MiB", bytes as f64 / 1_048_576.0),
    }
}

fn escape(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\0' => out.push('\u{fffd}'),
            other => out.push(other),
        }
    }
}

fn piece(out: &mut String, text: &str, mark: Option<&Mark>) {
    let Some(mark) = mark else {
        escape(out, text);
        return;
    };
    let _ = write!(out, "<span class={}>", mark.class);
    match &mark.link {
        Some(link) => {
            out.push_str("<a href=\"");
            escape(out, link);
            out.push_str("\">");
            escape(out, text);
            out.push_str("</a>");
        },
        None => escape(out, text),
    }
    out.push_str("</span>");
}

fn lines(out: &mut String, text: &str, marks: &[Mark]) {
    let mut next = 0;
    let mut start = 0;
    while start < text.len() {
        let end = text[start..].find('\n').map_or(text.len(), |at| start + at);
        let shown = start..start + text[start..end].trim_end_matches('\r').len();
        out.push_str(if shown.is_empty() { "<div>" } else { "<div><code>" });
        let mut at = shown.start;
        while next < marks.len() && marks[next].range.end <= at {
            next += 1;
        }
        let mut mark = next;
        while at < shown.end {
            match marks.get(mark).filter(|mark| mark.range.start < shown.end) {
                Some(found) => {
                    let from = found.range.start.max(at);
                    let to = found.range.end.min(shown.end);
                    piece(out, &text[at..from], None);
                    piece(out, &text[from..to], Some(found));
                    at = to;
                    mark += 1;
                },
                None => {
                    piece(out, &text[at..shown.end], None);
                    at = shown.end;
                },
            }
        }
        out.push_str(if shown.is_empty() { "</div>" } else { "</code></div>" });
        start = end + 1;
    }
}

fn name(address: &str) -> String {
    crate::download::address_filename(address)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| address.to_owned())
}

pub(super) fn page(
    address: &str,
    rows: &[(&str, String)],
    notes: &[String],
    text: &str,
    marks: &[Mark],
    wrap: bool,
) -> String {
    let mut out = String::with_capacity(text.len() * 2 + 4096);
    out.push_str("<!doctype html><meta charset=utf-8><title>");
    escape(&mut out, &name(address));
    let _ = write!(out, "</title><style>{STYLE}</style><header><h1>Source</h1><dl>");
    for (name, value) in rows {
        let _ = write!(out, "<div><dt>{name}</dt><dd>");
        escape(&mut out, value);
        out.push_str("</dd></div>");
    }
    out.push_str("</dl>");
    for note in notes {
        out.push_str("<p>");
        escape(&mut out, note);
        out.push_str("</p>");
    }
    out.push_str(if wrap {
        "</header><main class=wrap>"
    } else {
        "</header><main>"
    });
    lines(&mut out, text, marks);
    out.push_str("</main>");
    out
}
