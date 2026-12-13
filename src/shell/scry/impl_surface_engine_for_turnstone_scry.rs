// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl SurfaceEngine for TurnstoneScryEngine {
    fn engine_id(&self) -> &str {
        inker::routing::ENGINE_SCRYING_WEB
    }

    fn spawn(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<Box<dyn SurfaceProducer>, SurfaceError> {
        let producer = Rc::new(RefCell::new(self.factory.build_native(request)?));
        page_media::register(
            self.factory.id,
            Path::new(&request.profile.user_data_dir),
            &producer,
        );
        let fence = self
            .factory
            .synchronizer_for_profile(Path::new(&request.profile.user_data_dir))
            .map_err(|error| spawn_error("retain producer fence", error))?;
        let handle = fence.shared_handle().0 as usize as u64;
        let find = scrying_engine::webview2::WebViewFind::new(&producer.borrow());
        let prompts = scrying_engine::webview2::WebViewPrompts::new(&producer.borrow());
        let input = SharedNativeProducer::new(producer.clone());
        let input_navigation = shared_native_producer_new::InputNavigation::listen(&input)?;
        // Authenticate the first navigation through the same handlers as reload.
        producer
            .borrow()
            .load_url(&request.url)
            .map_err(|error| spawn_error("start initial navigation", error))?;
        Ok(Box::new(TurnstoneScryProducer {
            _input_navigation: input_navigation,
            inner: ScryingProducer::new(Box::new(input.clone()), Some(handle)),
            find,
            prompts,
            input,
            producer,
            _fence: fence,
        }))
    }
}
