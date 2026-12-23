use cartography::canvas::{PhysicsDevice, physics_device_for};

use super::Shell;

pub(super) const NATIVE_THRESHOLD: usize = 400;
const MAX_STALE_STEPS: u32 = 1;

pub(super) fn threshold_from(value: Option<&str>) -> Option<usize> {
    match value.map(str::trim) {
        None | Some("") => Some(NATIVE_THRESHOLD),
        Some(text) if text.eq_ignore_ascii_case("off") => None,
        Some(text) => Some(text.parse().unwrap_or(NATIVE_THRESHOLD)),
    }
}

pub(super) fn device_for(
    handles: &netrender::WgpuHandles,
    threshold: usize,
) -> PhysicsDevice {
    physics_device_for(handles)
        .with_threshold(threshold)
        .with_max_stale_steps(MAX_STALE_STEPS)
}

impl Shell {
    pub(super) fn bind_physics_device(&mut self) {
        if self.app.graph_runtimes.physics_device().is_some() {
            return;
        }
        let Some(host) = self.host.as_ref() else {
            return;
        };
        let Some(threshold) = threshold_from(std::env::var("TURNSTONE_GPU_PHYSICS").ok().as_deref())
        else {
            return;
        };
        let device = device_for(&host.renderer().wgpu_device.core, threshold);
        tracing::debug!(target: "turnstone::shell::render", threshold, "graph physics device bound");
        self.app.graph_runtimes.set_physics_device(Some(device));
    }

    pub(super) fn unbind_physics_device(&mut self) {
        if self.app.graph_runtimes.physics_device().is_some() {
            self.app.graph_runtimes.set_physics_device(None);
        }
    }
}

#[cfg(test)]
#[path = "physics_gpu_tests.rs"]
mod tests;
