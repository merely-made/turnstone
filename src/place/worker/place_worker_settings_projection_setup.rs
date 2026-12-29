use super::*;

impl PlaceWorkerSettings {
    pub(crate) fn projection_setup(
        &self,
        binding: &PlaceBindingV1,
        identity: &dyn crate::place::lanes::PlaceIdentity,
    ) -> Result<Option<crate::place::projection_host::ProjectionSetup>, String> {
        let Some(root) = self.knot_root.clone() else {
            return Ok(None);
        };
        let writer = PlaceSigner::new(identity, binding.moot.0)?;
        Ok(Some(crate::place::projection_host::ProjectionSetup {
            root,
            max_source_bytes: self.knot_max_source_bytes,
            moot: binding.moot.0,
            authority: root_grant_id(binding.moot.0),
            holder: identity.persona_public_key().to_bytes(),
            issuer: stickleback::WriterKey::public_key(&writer),
            clock: self.authority_clock,
        }))
    }
}
