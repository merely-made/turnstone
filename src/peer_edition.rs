use fetch::peer::PeerAssets;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Replay {
    pub body: String,
    pub assets: Arc<PeerAssets>,
}

pub(crate) fn engines(assets: Arc<PeerAssets>) -> Arc<inker::SessionRegistry<netrender::Scene>> {
    let held = pelt_core::native::HeldResources(assets.resources.clone());
    Arc::new(pelt_core::native::sessions_with_resources(held))
}
