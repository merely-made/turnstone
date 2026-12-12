// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[cfg(feature = "weld")]
pub(super) fn update_raw_frame(
    cached: &mut Option<ImportedSurfaceFrame>,
    frame: SurfaceFrame,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(), SurfaceError> {
    let NativeTextureHandle::D3d12Shared { handle, .. } = &frame.texture else {
        return Err(SurfaceError::Unsupported(
            "Turnstone's Weld importer supports Windows D3D12 shared textures only".into(),
        ));
    };
    if *handle == 0 || !matches!(&frame.sync, inker::SurfaceSyncHandle::None) {
        close_if_transferred(&frame.texture);
        return Err(SurfaceError::FrameAcquisitionFailed(
            "Weld's raw callback frame requires a valid handle and completed synchronization"
                .into(),
        ));
    }
    let format = match map_texture_format(&frame.format) {
        Ok(format) => format,
        Err(error) => {
            close_if_transferred(&frame.texture);
            return Err(error);
        },
    };
    let identity = FrameIdentity {
        source: FrameSource::RawDx12,
        epoch: frame.resource_epoch,
        width: frame.width,
        height: frame.height,
        format,
    };
    let reuse = match reuse_allocation(cached.as_ref().map(|existing| existing.identity), identity)
    {
        Ok(reuse) => reuse,
        Err(error) => {
            close_if_transferred(&frame.texture);
            return Err(error);
        },
    };
    if reuse {
        // A reusable producer may emit several paints for one allocation. Its
        // existing imported texture sees those writes directly. A transferred
        // handle is never reusable; close a malformed duplicate rather than
        // turning it into a per-frame handle leak.
        close_if_transferred(&frame.texture);
        return Ok(());
    }

    let NativeTextureHandle::D3d12Shared { handle, ownership } = frame.texture else {
        return Err(SurfaceError::Unsupported(
            "Turnstone's first surface importer supports Windows D3D12 shared textures only".into(),
        ));
    };
    if handle == 0 || frame.width == 0 || frame.height == 0 {
        close_transferred_handle(handle, ownership);
        return Err(SurfaceError::FrameAcquisitionFailed(
            "surface producer emitted an invalid D3D12 frame".into(),
        ));
    }

    let texture = if ownership == FrameHandleOwnership::Transferred {
        // Weld's callback copier has a D3D11-to-D3D12 cache-visible import
        // finish that is specific to CEF's shared texture path. Consume the
        // transferred handle through that helper; its frame Drop closes the
        // Win32 handle after OpenSharedHandle takes a resource reference.
        //
        // SAFETY: `handle` is non-null (checked above) and, per
        // `FrameHandleOwnership::Transferred`, is an owned Win32 shared-texture
        // handle this host is responsible for closing; `OwnedHandle` takes that
        // obligation once.
        let owned = unsafe {
            <std::os::windows::io::OwnedHandle as std::os::windows::io::FromRawHandle>::from_raw_handle(
                handle as *mut std::ffi::c_void,
            )
        };
        let native = welding::native_frame::Dx12SharedTexture::from_owned_handle(
            owned,
            PhysicalSize::new(frame.width, frame.height),
            format,
            frame.resource_epoch,
        )
        .map_err(|error| {
            SurfaceError::FrameAcquisitionFailed(format!(
                "D3D12 shared-texture import failed: {error}"
            ))
        })?;
        let host = welding::HostWgpuContext::new(device.clone(), queue.clone());
        welding::WgpuTextureImporter::import_owned_dx12_callback_frame(native, &host)
            .map(|imported| imported.texture)
            .map_err(|error| {
                SurfaceError::FrameAcquisitionFailed(format!(
                    "D3D12 shared-texture import failed: {error}"
                ))
            })?
    } else {
        // `FrameHandleOwnership::Borrowed` means the producer keeps custody of
        // this handle for the resource epoch. Duplicate it so Graft's safe frame
        // owns its own handle; the producer's stays untouched.
        let host = grafting::HostWgpuContext::new(device.clone(), queue.clone());
        let metadata = grafting::FrameMetadata {
            size: PhysicalSize::new(frame.width, frame.height),
            format,
            generation: frame.resource_epoch,
            producer_sync: grafting::SyncMechanism::ImplicitGlFlush,
        };
        // SAFETY: `handle` is non-null (checked above) and, per
        // `FrameHandleOwnership::Borrowed`, stays valid for this call.
        let borrowed = unsafe {
            std::os::windows::io::BorrowedHandle::borrow_raw(handle as *mut std::ffi::c_void)
        };
        let owned = borrowed.try_clone_to_owned().map_err(|error| {
            SurfaceError::FrameAcquisitionFailed(format!(
                "duplicating the producer's D3D12 shared handle failed: {error}"
            ))
        })?;
        let resource = grafting::Dx12SharedResource::from_owned_handle(owned);
        grafting::import_dx12_shared_texture(
            grafting::Dx12SharedTexture::new(metadata, resource, 0),
            &host,
        )
        .map_err(|error| {
            SurfaceError::FrameAcquisitionFailed(format!(
                "D3D12 shared-texture import failed: {error}"
            ))
        })?
    };
    *cached = Some(ImportedSurfaceFrame {
        resource_epoch: frame.resource_epoch,
        identity,
        texture,
    });
    Ok(())
}
