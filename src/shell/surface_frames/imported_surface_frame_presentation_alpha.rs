use super::*;

impl ImportedSurfaceFrame {
    pub(in super::super) fn presentation_alpha(&self) -> Result<netrender::SourceAlpha, String> {
        if self.identity.format.is_srgb() {
            return Err("staged native source requires encoded RGBA in a non-sRGB view; acquired sRGB view is unsupported".into());
        }
        match self.identity.source {
            #[cfg(all(feature = "weld", windows))]
            FrameSource::RawDx12 => Ok(netrender::SourceAlpha::Premultiplied),
            #[cfg(feature = "weld")]
            FrameSource::WeldOwned => Ok(netrender::SourceAlpha::Premultiplied),
            #[cfg(all(feature = "scry", windows))]
            FrameSource::ScryOwned => Ok(netrender::SourceAlpha::Premultiplied),
            #[cfg(feature = "servo")]
            FrameSource::ServoOwned => Ok(netrender::SourceAlpha::Premultiplied),
        }
    }

    pub(in super::super) fn dimensions(&self) -> [u32; 2] {
        [self.identity.width, self.identity.height]
    }

    pub(in super::super) fn view(&self) -> wgpu::TextureView {
        self.texture
            .create_view(&wgpu::TextureViewDescriptor::default())
    }
}
