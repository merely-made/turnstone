// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl ProducerFactory for TurnstoneScryFactory {
    fn build(
        &self,
        request: &SurfaceSpawnRequest,
    ) -> Result<Box<dyn WebSurfaceProducer>, SurfaceError> {
        let producer = self.build_native(request)?;
        producer
            .load_url(&request.url)
            .map_err(|error| spawn_error("start initial navigation", error))?;
        Ok(Box::new(producer))
    }
}
