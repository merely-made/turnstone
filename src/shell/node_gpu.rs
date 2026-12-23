use cartography::canvas::{GpuNodeDevice, gpu_node_device_for};

use super::Shell;

pub(super) fn nodes_enabled_from(value: Option<&str>) -> bool {
    !value.is_some_and(|text| text.trim().eq_ignore_ascii_case("off"))
}

impl Shell {
    pub(super) fn bind_map_devices(&mut self) {
        self.bind_node_device();
        #[cfg(feature = "canvas-gpu")]
        self.bind_physics_device();
    }

    pub(super) fn unbind_map_devices(&mut self) {
        self.unbind_node_device();
        #[cfg(feature = "canvas-gpu")]
        self.unbind_physics_device();
    }

    fn bind_node_device(&mut self) {
        if self.app.graph_runtimes.node_device().is_some() {
            return;
        }
        if !nodes_enabled_from(std::env::var("TURNSTONE_GPU_NODES").ok().as_deref()) {
            return;
        }
        let Some(host) = self.host.as_ref() else {
            return;
        };
        let handles = &host.renderer().wgpu_device.core;
        if let Some(reason) = GpuNodeDevice::lacking(handles) {
            tracing::info!(reason, "the map is not drawn on this graphics card");
            return;
        }
        let device = gpu_node_device_for(handles);
        tracing::debug!(target: "turnstone::shell::render", "graph node tier device bound");
        self.app.graph_runtimes.set_node_device(Some(device));
    }

    fn unbind_node_device(&mut self) {
        self.staged_node_textures.clear();
        if self.app.graph_runtimes.node_device().is_some() {
            self.app.graph_runtimes.set_node_device(None);
        }
    }

    pub(super) fn stage_graph_node_texture(&mut self, pane: crate::panes::PaneId) {
        let Some(host) = self.host.as_ref() else {
            return;
        };
        let renderer = host.renderer();
        match self.app.graph_pane_node_target(pane) {
            Some(target) => {
                renderer.stage_external_image(
                    netrender::external_image_key(target.key),
                    &target.view,
                    target.size,
                    netrender::SourceAlpha::Premultiplied,
                    target.generation,
                );
                self.staged_node_textures.insert(pane, target.key);
            },
            None => {
                if let Some(key) = self.staged_node_textures.remove(&pane) {
                    renderer.unregister_external_image(netrender::external_image_key(key));
                }
            },
        }
    }
}

#[cfg(test)]
#[path = "node_gpu_tests.rs"]
pub(super) mod tests;
