use super::*;

#[derive(Clone)]
pub(super) struct CompositeLayer {
    pub(super) id: u64,
    pub(super) changed: bool,
    pub(super) dimensions: [u32; 2],
    pub(super) alpha: Result<netrender::SourceAlpha, String>,
    pub(super) kind: SurfaceKind,
    pub(super) view: wgpu::TextureView,
    pub(super) raster: Option<wgpu::Texture>,
    pub(super) raster_scale: f32,
    pub(super) placement: ExternalTexturePlacement,
}
