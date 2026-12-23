use gemot_site::clip::{ClipPayloadV1, clip_body};
use gemot_site::editions::EditionBody;

pub(super) const SHARING_TOOL: &str = "turnstone";

pub fn clip_edition(
    source_url: &str,
    title: Option<&str>,
    selector: Option<&str>,
    knot_body: &str,
    created_ms: u64,
) -> Result<(EditionBody, Vec<u8>), String> {
    let payload = ClipPayloadV1::new(source_url, title, selector, knot_body);
    let body = clip_body(&payload, SHARING_TOOL, created_ms).map_err(|e| e.to_string())?;
    Ok((body, payload.encode().map_err(|e| e.to_string())?))
}
