use super::*;

pub(in super::super) fn capture_composed(
    host: &SurfaceHost,
    layers: &[CompositeLayer],
    w: u32,
    h: u32,
    path: &Path,
) -> bool {
    let Ok(frame) = capture_target(host, layers, w, h) else {
        return false;
    };
    let rgba = read_texture_rgba(host, &frame, w, h);
    if rgba.is_empty() {
        return false;
    }
    let Ok(file) = std::fs::File::create(path) else {
        return false;
    };
    image::codecs::png::PngEncoder::new(file)
        .write_image(&rgba, w, h, image::ExtendedColorType::Rgba8)
        .is_ok()
}
