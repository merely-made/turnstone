use super::*;

pub(super) struct PlannedScene {
    pub(super) id: u64,
    pub(super) kind: SurfaceKind,
    pub(super) placement: ExternalTexturePlacement,
    pub(super) dims: (u32, u32),
    pub(super) scale: f32,
    pub(super) scene: Scene,
    pub(super) clear: wgpu::Color,
}
