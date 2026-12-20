use super::*;

impl SessionEngine<Scene> for KnotAuthoringEngine {
    fn engine_id(&self) -> &str {
        ENGINE_ID
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        if inker::engine::is_retired_knot_format(&request.address, None) {
            return Err(SessionError::Unsupported(inker::engine::RETIRED_KNOT_FORMAT.into()));
        }
        if !is_knot_address(&request.address) {
            return Err(SessionError::Unsupported(format!(
                "{} is not a Knot document",
                request.address
            )));
        }
        let (hub, visiting) = match parse_place_held_address(&request.address) {
            Some((root, _)) => {
                let visits = self.visits.lock().map_err(|_| {
                    SessionError::SpawnFailed("the Knot visit registry is poisoned".into())
                })?;
                if visits.is_local(&root) {
                    let hub = self.hub.clone().ok_or_else(|| {
                        SessionError::SpawnFailed(Self::no_local_vault(&request.address))
                    })?;
                    (hub, false)
                } else {
                    let hub = visits.holder(&root).ok_or_else(|| {
                        SessionError::SpawnFailed(format!(
                            "no visit is open to the mere holding {}",
                            request.address
                        ))
                    })?;
                    (hub, true)
                }
            },
            None => {
                let hub = self.hub.clone().ok_or_else(|| {
                    SessionError::SpawnFailed(Self::no_local_vault(&request.address))
                })?;
                (hub, false)
            },
        };
        let opened = hub
            .open(&request.address)
            .map_err(SessionError::SpawnFailed)?;
        Ok(Box::new(KnotDocumentSession::new(
            hub,
            opened,
            request.viewport,
            self.auto_resolve,
            self.auto_run,
            visiting,
        )))
    }
}
