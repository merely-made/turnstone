use gemot_site::clip::{ClipPayloadV1, clip_body};
use gemot_site::editions::{EditionOperation, EditionWriter};

const CLIP_TOOL: &str = "turnstone";

pub fn clip_edition(
    source_url: &str,
    title: Option<&str>,
    selector: Option<&str>,
    knot_body: &str,
    writer: &mut EditionWriter,
    created_ms: u64,
) -> Result<(EditionOperation, Vec<u8>), String> {
    let payload = ClipPayloadV1::new(source_url, title, selector, knot_body);
    let body = clip_body(&payload, CLIP_TOOL, created_ms).map_err(|e| e.to_string())?;
    let operation = writer.append(&body).map_err(|e| e.to_string())?;
    Ok((operation, payload.encode().map_err(|e| e.to_string())?))
}
