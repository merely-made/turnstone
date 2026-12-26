use super::*;

impl Shell {
    pub(super) fn start_peer_services(&mut self) {
        let root = self.app.identity.clone();
        let Some(root) = root.filter(|_| !self.app.network.is_offline()) else {
            return;
        };
        if self.shared_knot_service.is_none() {
            self.shared_knot_service = start_share_reader(root.clone());
        }
        if let Some(source) = self.pending_publish_source.take() {
            self.publish_service = start_publishing(source, root);
        }
    }
}

#[cfg(feature = "peers")]
pub(super) fn start_publishing(
    source: crate::publish_service::PublishSource,
    root: Arc<crate::identity::RootIdentity>,
) -> Option<Arc<crate::publish_service::KnotPublishingService>> {
    match crate::publish_service::KnotPublishingService::start(source, root) {
        Ok(service) => Some(Arc::new(service)),
        Err(error) => {
            tracing::warn!(%error, "Knot publishing is unavailable");
            None
        },
    }
}

#[cfg(not(feature = "peers"))]
pub(super) fn start_publishing(
    _: crate::publish_service::PublishSource,
    _: Arc<crate::identity::RootIdentity>,
) -> Option<Arc<crate::publish_service::KnotPublishingService>> {
    None
}
