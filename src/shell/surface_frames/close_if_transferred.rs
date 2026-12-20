use super::*;

pub(super) fn close_if_transferred(texture: &NativeTextureHandle) {
    if let NativeTextureHandle::D3d12Shared { handle, ownership } = texture {
        close_transferred_handle(*handle, *ownership);
    }
}
