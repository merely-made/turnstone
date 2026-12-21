use super::*;

impl SurfaceEngine for TurnstoneScryEngine {
    fn engine_id(&self) -> &str {
        inker::routing::ENGINE_SCRYING_WEB
    }

    fn spawn(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<Box<dyn SurfaceProducer>, SurfaceError> {
        self.factory
            .spawn_surface(request, None)
            .map(|(surface, _)| surface)
    }
}

impl TurnstoneScryFactory {
    pub(in crate::shell) fn spawn_surface(
        &self,
        request: &SurfaceSpawnRequest,
        session: Option<uuid::Uuid>,
    ) -> Result<(Box<dyn SurfaceProducer>, Arc<Dx12FenceSynchronizer>), SurfaceError> {
        let (producer, fence) = self.build_native(request)?;
        let producer = Rc::new(RefCell::new(producer));
        if let Some(session) = session {
            page_media::register(self.id, session, &producer);
        }
        let handle = fence.shared_handle().0 as usize as u64;
        let find = scrying_engine::webview2::WebViewFind::new(&producer.borrow());
        let prompts = scrying_engine::webview2::WebViewPrompts::new(&producer.borrow());
        let input = SharedNativeProducer::new(producer.clone());
        let input_navigation = shared_native_producer_new::InputNavigation::listen(&input)?;
        producer
            .borrow()
            .load_url(&request.url)
            .map_err(|error| spawn_error("start initial navigation", error))?;
        Ok((
            Box::new(TurnstoneScryProducer {
                _input_navigation: input_navigation,
                inner: ScryingProducer::new(Box::new(input.clone()), Some(handle)),
                find,
                prompts,
                input,
                producer,
                _fence: fence.clone(),
            }),
            fence,
        ))
    }
}
