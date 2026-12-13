// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use inker::SurfaceError;

/// CEF OnPaint uses sRGB-tagged encoded bytes. Turnstone's native aperture
/// takes the same encoded bytes in a non-sRGB view. A compatible texture copy
/// preserves them (sampling the sRGB view would linearize the colours).
pub(in crate::shell) fn encoded_frame(
    image: welding::ImportedTexture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<welding::ImportedTexture, SurfaceError> {
    use wgpu::{TextureFormat as F, TextureUsages as U};
    let format = image.format.remove_srgb_suffix();
    if !matches!(format, F::Bgra8Unorm | F::Rgba8Unorm)
        || image.texture.format() != image.format
        || image.size != image.texture.size()
        || image.size.depth_or_array_layers != 1
    {
        return Err(SurfaceError::Unsupported("invalid Weld SDR image".into()));
    }
    if image.format == format {
        return Ok(image);
    }
    if !image.texture.usage().contains(U::COPY_SRC) {
        return Err(SurfaceError::Unsupported(
            "Weld sRGB source cannot be copied as encoded bytes".into(),
        ));
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Turnstone encoded Weld image"),
        size: image.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC,
        view_formats: &[],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_texture(
        image.texture.as_image_copy(),
        texture.as_image_copy(),
        image.size,
    );
    queue.submit([encoder.finish()]);
    Ok(welding::ImportedTexture {
        view: texture.create_view(&Default::default()),
        texture,
        format,
        ..image
    })
}
