use super::*;

impl TurnstoneScryFactory {
    pub(in super::super) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        download_dir: PathBuf,
    ) -> Self {
        Self {
            id: NEXT_FACTORY_ID.fetch_add(1, Ordering::Relaxed),
            owner: std::thread::current().id(),
            host: HostWgpuContext::new(device, queue),
            download_dir,
            fences: Mutex::new(HashMap::new()),
        }
    }

    pub(in super::super) fn synchronizer_for_profile(
        &self,
        profile: &Path,
    ) -> Result<Arc<Dx12FenceSynchronizer>, String> {
        self.fences
            .lock()
            .map_err(|_| "Scry producer-fence lookup was poisoned".to_owned())?
            .get(profile)
            .and_then(Weak::upgrade)
            .ok_or_else(|| "Scry has no live producer fence for this profile".to_owned())
    }

    pub(super) fn composition_root(&self) -> Result<Arc<PlatformCompositionRoot>, SurfaceError> {
        require_owner_thread(self.owner)?;
        COMPOSITION_ROOTS.with(|roots| {
            let mut roots = roots.borrow_mut();
            roots.retain(|_, root| root.strong_count() != 0);
            if let Some(root) = roots.get(&self.id).and_then(Weak::upgrade) {
                return Ok(root);
            }
            let root = PlatformCompositionRoot::new_offscreen(PhysicalSize::new(1, 1))
                .map_err(|error| spawn_error("create capture-only composition root", error))?;
            roots.insert(self.id, Arc::downgrade(&root));
            Ok(root)
        })
    }
}
