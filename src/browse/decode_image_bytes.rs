use super::*;

pub(crate) fn decode_image_bytes(bytes: &[u8]) -> Option<DecodedImage> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(DecodedImage {
        width,
        height,
        rgba: image.into_raw(),
    })
}
