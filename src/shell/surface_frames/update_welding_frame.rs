// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[cfg(feature = "weld")]
pub(super) fn update_welding_frame(
    cached: &mut Option<ImportedSurfaceFrame>,
    frame: SurfaceFrame,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(), SurfaceError> {
    let (native, identity) = prepare_welding_frame(frame)?;
    // Presentation uses encoded bytes without hardware sRGB decoding.
    let identity = FrameIdentity {
        format: identity.format.remove_srgb_suffix(),
        ..identity
    };
    reuse_allocation(cached.as_ref().map(|existing| existing.identity), identity)?;
    // Callback handoff requires Weld's cache-visible read on every paint,
    // including another write to the same allocation epoch.
    let host = welding::HostWgpuContext::new(device.clone(), queue.clone());
    #[cfg(windows)]
    let imported = match native {
        welding::NativeFrame::HostImportedTexture { .. } => {
            welding::WgpuTextureImporter::import(native, &host)
        },
        welding::NativeFrame::Dx12SharedTexture(native) => {
            welding::WgpuTextureImporter::import_owned_dx12_callback_frame(native, &host)
        },
        _ => {
            return Err(SurfaceError::Unsupported(
                "Windows Weld requires a D3D12 frame".into(),
            ));
        },
    };
    #[cfg(target_os = "macos")]
    let imported = if matches!(
        native,
        welding::NativeFrame::MetalTextureRef(_) | welding::NativeFrame::HostImportedTexture { .. }
    ) {
        welding::WgpuTextureImporter::import(native, &host)
    } else {
        return Err(SurfaceError::Unsupported(
            "macOS Weld requires a Metal frame".into(),
        ));
    };
    let imported = imported.map_err(|error| {
        SurfaceError::FrameAcquisitionFailed(format!("Weld frame import failed: {error}"))
    })?;
    let imported = super::super::weld::encoded_frame(imported, device, queue)?;
    *cached = Some(ImportedSurfaceFrame {
        resource_epoch: identity.epoch,
        identity,
        texture: imported.texture,
    });
    Ok(())
}
