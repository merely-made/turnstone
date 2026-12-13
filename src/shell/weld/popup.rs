// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! CEF widget paints are not top-level browsing contexts. Fold them into
//! the page texture before native staging: the page owns a single aperture.
use crate::shell::{CompositeLayer, NodeDocuments, render};
use genet_winit_host::SurfaceHost;
use inker::SurfaceRect;
use netrender::{SourceAlpha, external_texture::ExternalTexturePlacement};

pub(in crate::shell) struct Popup {
    image: welding::ImportedTexture,
    rect: SurfaceRect,
}

fn destination(rect: SurfaceRect) -> [f32; 4] {
    let x = rect.x as f32;
    let y = rect.y as f32;
    [x, y, x + rect.width as f32, y + rect.height as f32]
}

impl NodeDocuments {
    pub(in crate::shell) fn poll_popup(
        &mut self,
        node: uuid::Uuid,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<bool, String> {
        let Some(producer) = self.get_mut(&node).and_then(|c| c.surface_producer_mut()) else {
            return Ok(false);
        };
        let paint = producer.acquire_popup_frame().map_err(|e| e.to_string())?;
        // Visibility and placement are separate from the paint mailbox.
        let rect = producer.popup_rect();
        let Some(state) = self.hosted.get_mut(&node) else {
            return Ok(false);
        };
        let Some(rect) = rect.filter(|r| r.width > 0 && r.height > 0) else {
            return Ok(state.popup.take().is_some());
        };
        if let Some(paint) = paint {
            let image = weld_engine::into_welding_popup_texture(paint.frame)
                .map_err(|_| "unexpected popup payload".to_string())?;
            let image =
                super::encoded_frame(image, device, queue).map_err(|error| error.to_string())?;
            if image.size.width == 0 || image.size.height == 0 {
                return Err("invalid Weld widget texture".into());
            }
            state.popup = Some(Popup { image, rect });
            return Ok(true);
        }
        if let Some(popup) = &mut state.popup
            && popup.rect != rect
        {
            popup.rect = rect;
            return Ok(true);
        }
        Ok(false)
    }
}

impl Popup {
    /// The page-local target clips the widget to its own content. Neither a
    /// second source key nor an unclipped overlay may cover adjacent panes.
    pub(in crate::shell) fn composite(&self, host: &SurfaceHost, page: &mut CompositeLayer) {
        let [width, height] = page.dimensions;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let target = host.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("Turnstone Weld page with widget"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        render::clear_composition_target(host, &view);
        for (source, dest) in [
            (&page.view, [0., 0., width as f32, height as f32]),
            (&self.image.view, destination(self.rect)),
        ] {
            host.renderer().compose_external_texture(
                source,
                &view,
                format,
                width,
                height,
                ExternalTexturePlacement::new(dest).with_alpha(SourceAlpha::Premultiplied),
            );
        }
        page.view = view;
        page.raster = Some(target);
    }
}

#[test]
fn widget_uses_page_local_physical_edges_even_at_negative_offsets() {
    assert_eq!(
        destination(SurfaceRect {
            x: -4,
            y: 10,
            width: 140,
            height: 90
        }),
        [-4., 10., 136., 100.]
    );
}
