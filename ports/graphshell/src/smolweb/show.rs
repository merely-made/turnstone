use inker::{Block, DocumentProvenance, Engine, EngineDocument, EngineInput, InlineSpan};
use url::Url;

pub fn shown_document(address: &str, title: &str, bytes: &[u8]) -> Result<String, String> {
    let mut document = rendered(
        &nematic::gemtext::GemtextEngine::new(),
        "text/gemini",
        address,
        title,
        bytes,
    )?;
    let base = Url::parse(address).map_err(|error| error.to_string())?;
    for block in &mut document.blocks {
        resolve(block, &base);
    }
    serde_json::to_string(&document).map_err(|error| error.to_string())
}

pub fn shown_menu(address: &str, title: &str, bytes: &[u8]) -> Result<String, String> {
    let mut document = rendered(
        &nematic::gopher::GopherEngine::new(),
        "application/gopher-menu",
        address,
        title,
        bytes,
    )?;
    for block in &mut document.blocks {
        let Block::Menu { rows } = block else {
            continue;
        };
        for row in rows {
            if let [InlineSpan::Submit { target, spans }] = row.label.as_mut_slice() {
                row.target = Some(std::mem::take(target));
                row.label = std::mem::take(spans);
            }
        }
    }
    serde_json::to_string(&document).map_err(|error| error.to_string())
}

/// Form fields and request links stay as text: nothing is sent to a node from here.
pub fn shown_micron(address: &str, title: &str, bytes: &[u8]) -> Result<String, String> {
    let document = rendered(
        &nematic::MicronEngine::new(),
        "text/micron",
        address,
        title,
        bytes,
    )?;
    serde_json::to_string(&document).map_err(|error| error.to_string())
}

pub(super) fn micron_title(address: &str, text: &str) -> Option<String> {
    nematic::MicronEngine::new()
        .render(&EngineInput::new(address, text))
        .ok()?
        .title
}

pub fn shown_markdown(address: &str, title: &str, bytes: &[u8]) -> Result<String, String> {
    let document = rendered(
        &nematic::markdown::MarkdownEngine::new(),
        "text/markdown",
        address,
        title,
        bytes,
    )?;
    serde_json::to_string(&document).map_err(|error| error.to_string())
}

fn rendered(
    engine: &dyn Engine,
    media_type: &str,
    address: &str,
    title: &str,
    bytes: &[u8],
) -> Result<EngineDocument, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "Held text is not UTF-8")?;
    let input = EngineInput::new(address, text).with_content_type(media_type);
    let mut document = engine.render(&input).map_err(|error| error.to_string())?;
    document.title.get_or_insert_with(|| title.to_owned());
    document.provenance =
        DocumentProvenance::for_engine(pelt_core::native::DOCUMENT_ENGINE_ID, address);
    Ok(document)
}

fn resolve(block: &mut Block, base: &Url) {
    match block {
        Block::Paragraph { spans } => {
            for span in spans {
                if let InlineSpan::Link { url, .. } = span
                    && let Ok(whole) = base.join(url)
                {
                    *url = whole.into();
                }
            }
        },
        Block::List { items, .. } => {
            for block in items.iter_mut().flatten() {
                resolve(block, base);
            }
        },
        _ => {},
    }
}
