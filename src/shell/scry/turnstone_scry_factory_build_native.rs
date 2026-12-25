use super::*;

impl TurnstoneScryFactory {
    pub(super) fn build_native(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<(PlatformWebSurfaceProducer, Arc<Dx12FenceSynchronizer>), SurfaceError> {
        require_owner_thread(self.owner)?;
        let profile = profile_path(&request.profile.user_data_dir)?;
        if request.fence_handle.is_some() {
            return Err(SurfaceError::SpawnFailed(
                "Scry capture uses a dedicated producer fence; a raw spawn fence cannot replace its synchronizer".into(),
            ));
        }
        let fence = Arc::new(
            Dx12FenceSynchronizer::new(&self.host)
                .map_err(|error| spawn_error("create producer DX12 fence", error))?,
        );
        std::fs::create_dir_all(&profile).map_err(|error| {
            SurfaceError::SpawnFailed(format!(
                "could not create Scry profile {}: {error}",
                profile.display()
            ))
        })?;
        let root = self.composition_root()?;
        let config = PlatformWebSurfaceConfig::new(
            PhysicalSize::new(request.width.max(1), request.height.max(1)),
            &profile,
        )
        .with_download_dir(&self.download_dir)
        .with_dx12_fence_synchronizer(fence.clone());
        let mut producer = unsafe { PlatformWebSurfaceProducer::new_attached(&root, config) }
            .map_err(|error| spawn_error("construct WebView2 capture producer", error))?;
        let filter = request.request_filter.as_ref();
        producer
            .set_request_filter(filter.map(scrying_engine::translation::map_request_filter))
            .map_err(|error| spawn_error("check the page's requests", error))?;
        Ok((producer, fence))
    }
}
