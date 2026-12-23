use genet_documents::LiverySessionEngine;
use genet_scripted_dom::form_encoding::Encoding;
use inker::{DocumentSession, SessionEngine, SessionError, SessionSpawnRequest};
use netrender::Scene;

use crate::application::SourceView;
use crate::page_text;

mod colour;
mod local;
mod write;

pub(crate) use local::{is_local, local};

pub(crate) const ENGINE_ID: &str = "turnstone.source";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Copy {
    Page,
    Arriving,
    Stopped,
    Separate,
    Local,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stamp {
    pub address: String,
    pub copy: Option<Copy>,
    pub fetched_at_ms: u64,
    pub size: usize,
    pub note: Option<String>,
    pub view: SourceView,
}

pub(crate) struct Source<'a> {
    pub address: &'a str,
    pub content_type: Option<&'a str>,
    pub bytes: &'a [u8],
    pub whole: usize,
    pub fetched_at_ms: Option<u64>,
    pub copy: Copy,
    pub encoding: Option<&'static Encoding>,
}

pub(crate) fn takes(content_type: Option<&str>) -> bool {
    let media = page_text::media_type(content_type);
    page_text::is_json(&media) || page_text::is_script(&media) || media == "text/css"
}

pub(crate) fn document(source: &Source<'_>, view: &SourceView) -> String {
    let encoding =
        page_text::encoding(source.bytes, source.content_type, source.address, source.encoding);
    let shown = source.bytes.len().min(view.shown_kib.saturating_mul(1024));
    let decode = |bytes| {
        page_text::decode(
            bytes,
            source.content_type,
            source.address,
            Some(encoding.encoding),
        )
        .source
    };
    let mut text = decode(&source.bytes[..shown]);
    if shown < source.whole {
        text.truncate(text.trim_end_matches('\u{fffd}').len());
    }
    let marks = colour::marks(source, encoding.encoding, &text, view.coloured_kib);
    let mut rows = vec![
        ("Address", source.address.to_owned()),
        (
            "Type",
            source.content_type.unwrap_or("not given").to_owned(),
        ),
        (
            "Encoding",
            if page_text::guessed(source.bytes, source.content_type, source.encoding) {
                format!("{} (guessed)", encoding.encoding.name())
            } else {
                encoding.encoding.name().to_owned()
            },
        ),
        ("Size", write::size(source.whole)),
    ];
    if let Some(at) = source.fetched_at_ms {
        rows.push(("Fetched", crate::place::utc_ms(at)));
    }
    let mut notes = Vec::new();
    match source.copy {
        Copy::Page | Copy::Local => {},
        Copy::Arriving => {
            notes.push("The page is still loading. This is what has arrived so far.".to_owned())
        },
        Copy::Stopped => {
            notes.push("Loading was stopped. This is what had arrived.".to_owned())
        },
        Copy::Separate => notes.push(
            "This copy was fetched on its own, without the page's sign-in, so it can differ from \
             what the page shows."
                .to_owned(),
        ),
    }
    if shown < source.whole {
        notes.push(format!(
            "Only the first {} are shown.",
            write::size(shown)
        ));
    }
    write::page(source.address, &rows, &notes, &text, &marks, view.wrap)
}

pub(crate) fn notice(address: &str, note: &str) -> String {
    write::page(
        address,
        &[("Address", address.to_owned())],
        &[note.to_owned()],
        "",
        &[],
        true,
    )
}

pub(crate) fn open(
    address: &str,
    document: String,
    viewport: (u32, u32),
) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
    let address = address.split_once('#').map_or(address, |(page, _)| page);
    LiverySessionEngine::new(pelt_core::native::HeldResources(Default::default())).spawn(
        &SessionSpawnRequest::new(address)
            .with_viewport(viewport.0, viewport.1)
            .with_body(document)
            .with_content_type("text/html;charset=utf-8"),
    )
}

pub(crate) struct SourceSessionEngine(pub SourceView);

impl SessionEngine<Scene> for SourceSessionEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        let held;
        let source = match request.body_bytes() {
            Some(bytes) => Source {
                address: &request.address,
                content_type: request.content_type.as_deref(),
                bytes,
                whole: bytes.len(),
                fetched_at_ms: None,
                copy: Copy::Page,
                encoding: None,
            },
            None => {
                held = local(&request.address, self.0.shown_kib.saturating_mul(1024))
                    .unwrap_or_else(|| Err("the source view needs the page's own bytes".into()))
                    .map_err(SessionError::Unsupported)?;
                held.source(&request.address)
            },
        };
        open(
            &request.address,
            document(&source, &self.0),
            request.viewport,
        )
    }
}

#[cfg(test)]
#[path = "page_source/tests.rs"]
mod tests;
