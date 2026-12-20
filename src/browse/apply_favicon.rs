use super::*;

pub fn apply_favicon(
    canvas: &mut Canvas,
    node: Uuid,
    owner_url: &str,
    bytes: &[u8],
) -> Vec<Effect> {
    if !still_current(canvas, node, owner_url) {
        tracing::info!(%node, url = %owner_url, "favicon for a superseded node; dropped");
        return Vec::new();
    }
    let Some(decoded) = decode_image_bytes(bytes) else {
        return Vec::new();
    };
    let Some(png) = crate::session::encode_rgba_png(&decoded.rgba, decoded.width, decoded.height)
    else {
        return Vec::new();
    };
    let digest = *eidetic::Hash::of(&png).as_bytes();
    let image = kernel::types::ImageRef::new(digest, decoded.width, decoded.height);
    let changed = canvas.set_node_favicon_for(node, image);
    canvas.register_resolved_image(digest, decoded.rgba, decoded.width, decoded.height);
    let mut effects = vec![Effect::StoreImage {
        hex: image.hex(),
        bytes: png,
    }];
    if changed {
        tracing::info!(url = %owner_url, "node favicon enriched from the page");
        effects.push(Effect::SaveSession);
    }
    effects.push(Effect::Redraw);
    effects
}
