pub(super) struct WindowRecovery {
    pub(super) subscription: genet_render_host::RecoverySubscription,
    pub(super) detached_generation: Option<u64>,
    pub(super) surface_failure: Option<(u64, String)>,
}
