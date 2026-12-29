use super::*;

impl LiveLanes {
    pub(crate) fn leave_and_wait(&mut self) {
        if let (Some(joined), Some(runtime)) = (self.joined.take(), self._runtime.as_ref()) {
            runtime.block_on(joined.leave_and_wait());
        }
    }

    #[cfg(test)]
    pub(crate) fn abandon(mut self) {
        if let Some(runtime) = self._runtime.take() {
            runtime.shutdown_background();
        }
        std::mem::forget(self);
    }

    #[cfg(test)]
    pub(crate) fn freeze(&self, hold: std::time::Duration) {
        let handle = self
            ._runtime
            .as_ref()
            .expect("lane runtime is present")
            .handle();
        for _ in 0..4 {
            handle.spawn(async move {
                std::thread::sleep(hold);
            });
        }
    }

    pub(super) fn joined(&self) -> &JoinedLanes {
        self.joined.as_ref().expect("lanes are taken only in drop")
    }

    pub(super) fn counter_handles(&self) -> LaneCounters {
        let joined = self.joined();
        let mut handles = joined.moot.status_handles().to_vec();
        handles.push(joined.graph.status_handle());
        handles.push(joined.chat.status_handle());
        handles.push(joined.group_keys.status_handle());
        LaneCounters {
            catalogue: Arc::clone(&self.catalogue),
            catalogue_clock: Arc::clone(&self.catalogue_clock),
            handles,
            projection: self
                .projection
                .as_ref()
                .map(ProjectionServing::watch_counters),
        }
    }

    pub(crate) fn ops_received(&self) -> [u64; 11] {
        let joined = self.joined();
        let gemot = joined.moot.sync_status();
        [
            gemot[0].ops_received,
            gemot[1].ops_received,
            gemot[2].ops_received,
            gemot[3].ops_received,
            gemot[4].ops_received,
            gemot[5].ops_received,
            gemot[6].ops_received,
            gemot[7].ops_received,
            joined.graph.sync_status().ops_received,
            joined.chat.sync_status().ops_received,
            joined.group_keys.sync_status().ops_received,
        ]
    }

    pub(crate) fn projection_snapshot(&self) -> Option<crate::place::PlaceProjectionSnapshot> {
        self.projection.as_ref().map(ProjectionServing::snapshot)
    }

    pub(crate) fn rendezvous(&self) -> (Vec<String>, usize) {
        (self.local_rendezvous.clone(), self.dialed_rendezvous)
    }

    pub(crate) fn sync_snapshot(&self) -> Vec<crate::place::PlaceLaneSnapshot> {
        const NAMES: [&str; 11] = [
            "gemot/constitution/v1",
            "gemot/delegation/v1",
            "gemot/membership/v1",
            "gemot/records/v1",
            "gemot/standing/v1",
            "gemot/tulpa/v1",
            "gemot/flora/v1",
            gemot::moot::GEMOT_DIRECTORY_LANE,
            COMMONS_ENCRYPTED_GRAPH_LANE,
            "commons/chat/v1",
            stickleback::GROUP_KEY_LANE,
        ];
        let joined = self.joined();
        let statuses = joined.moot.sync_status().into_iter().chain([
            joined.graph.sync_status(),
            joined.chat.sync_status(),
            joined.group_keys.sync_status(),
        ]);
        NAMES
            .into_iter()
            .zip(statuses)
            .map(|(name, status)| crate::place::PlaceLaneSnapshot {
                name,
                syncing: status.syncing,
                sync_rounds: status.sync_rounds,
                ops_received: status.ops_received,
                last_activity_ms: status.last_activity_ms,
            })
            .collect()
    }

    pub(crate) fn publish_graph(
        &self,
        operation: stickleback::Operation<EncryptedCommonsExt>,
    ) -> Result<(), String> {
        self.joined()
            .graph
            .publish(operation)
            .map_err(|error| format!("publish graph operation: {error}"))
    }

    pub(crate) fn publish_chat(
        &self,
        operation: stickleback::Operation<ChatExt>,
    ) -> Result<(), String> {
        self.joined()
            .chat
            .publish(operation)
            .map_err(|error| format!("publish chat operation: {error}"))
    }

    pub(crate) fn publish_group_key(
        &self,
        operation: stickleback::Operation<GroupKeyExt>,
    ) -> Result<(), String> {
        self.joined()
            .group_keys
            .publish(operation)
            .map_err(|error| format!("publish group-key frame: {error}"))
    }

    pub(crate) fn publish_membership(
        &self,
        operation: stickleback::Operation<gemot::moot::MootGroupExt>,
    ) -> Result<(), String> {
        self.joined()
            .moot
            .publish_membership(operation)
            .map_err(|error| format!("publish membership operation: {error}"))
    }

    pub(crate) fn publish_constitution(
        &self,
        operation: stickleback::Operation<gemot::moot::constitution::ConstitutionExt>,
    ) -> Result<(), String> {
        self.joined()
            .moot
            .publish_constitution(operation)
            .map_err(|error| {
                format!(
                    "The Moot recorded its amendment locally; reconnect to notify peers: {error}"
                )
            })
    }

    pub(crate) fn withdraw_projection_grants(
        &self,
        statements: &[insigne::delegation::SignedDelegationRevocation],
    ) -> Result<(), String> {
        let Some(serving) = &self.projection else {
            return Ok(());
        };
        statements
            .iter()
            .try_for_each(|statement| serving.withdraw(statement))
    }

    pub(crate) fn publish_delegation(
        &self,
        operation: stickleback::Operation<gemot::moot::delegation::MootDelegationExt>,
    ) -> Result<(), String> {
        self.joined()
            .moot
            .publish_delegation(operation)
            .map_err(|error| format!("publish delegation operation: {error}"))
    }
}
