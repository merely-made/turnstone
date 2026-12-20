use super::*;

#[cfg(feature = "scry")]
impl ScryingFrameImporter {
    pub(in super::super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        synchronizer: std::sync::Arc<Dx12FenceSynchronizer>,
    ) -> Self {
        let host = HostWgpuContext::new(device.clone(), queue.clone());
        Self {
            importer: WgpuTextureImporter::with_synchronizer(host, Box::new(synchronizer.clone())),
            synchronizer,
            stats: std::cell::Cell::new(ScryingFrameStats::default()),
        }
    }

    pub(in super::super) fn stats(&self) -> ScryingFrameStats {
        self.stats.get()
    }

    pub(in super::super) fn fence_handle(&self) -> u64 {
        self.synchronizer.shared_handle().0 as u64
    }
}
