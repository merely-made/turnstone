use super::*;

impl Drop for LiveLanes {
    fn drop(&mut self) {
        let runtime = self._runtime.take().expect("lane runtime is taken once");
        if let Some(accept) = self.projection.as_mut().and_then(ProjectionServing::abort) {
            runtime.block_on(async {
                let _ = accept.await;
            });
        }
        self.projection = None;
        if let Some(watcher) = self.watcher.take() {
            watcher.abort();
            runtime.block_on(async {
                let _ = watcher.await;
            });
        }
        self.joined = None;
        if let Err(error) = runtime.block_on(self._transport.close()) {
            tracing::warn!(%error, "place transport did not close cleanly");
        }
        runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    }
}
