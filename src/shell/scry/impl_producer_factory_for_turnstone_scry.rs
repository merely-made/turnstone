use super::*;

impl ProducerFactory for TurnstoneScryFactory {
    fn build(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<Box<dyn WebSurfaceProducer>, SurfaceError> {
        let (producer, _) = self.build_native(request)?;
        producer
            .load_url(&request.url)
            .map_err(|error| spawn_error("start initial navigation", error))?;
        Ok(Box::new(producer))
    }
}
