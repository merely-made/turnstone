use block_adapter::{GuestAdapter, GuestEngine};
use graphshell::capsule_applet::{BLOCK_ADAPTER, CapsuleMount};

pub fn attach_reviewed(
    engine: &GuestEngine,
    mount: &CapsuleMount,
    bytes: &[u8],
) -> Result<GuestAdapter, String> {
    if !mount.is_block_adapter() || !mount.permits(BLOCK_ADAPTER) {
        return Err("This component has not been approved as a block adapter".into());
    }
    if !mount.verify_component(bytes) {
        return Err("The component is not the one that was reviewed".into());
    }
    GuestAdapter::attach(engine, bytes, &mount.granted())
}
