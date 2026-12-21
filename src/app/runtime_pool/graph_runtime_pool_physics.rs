use super::*;

impl GraphRuntimePool {
    pub fn physics(&self) -> PhysicsChoice {
        PhysicsChoice::live(self.active_canvas())
    }

    pub fn physics_law(&self) -> PhysicsLaw {
        self.physics().law
    }

    pub fn physics_overlays(&self) -> Vec<PhysicsOverlay> {
        self.physics().overlays
    }

    pub fn physics_kind_source(&self) -> PhysicsKindSource {
        self.physics().kind
    }

    pub fn physics_mass_source(&self) -> PhysicsMassSource {
        self.physics().mass
    }

    pub fn physics_depth_source(&self) -> PhysicsDepthSource {
        self.physics().depth
    }

    pub fn physics_profile_id(&self) -> Option<&'static str> {
        self.physics().profile_id()
    }

    pub(crate) fn edit_canvas_physics(
        canvas: &mut Canvas,
        edit: impl FnOnce(&mut PhysicsChoice),
    ) -> Result<(), OverlayRefusal> {
        let write = cartography::canvas::physics_controls::edit_physics(canvas, edit);
        if let Some(error) = write.error {
            tracing::warn!(%error, "the canvas refused the physics change");
        }
        write.refusal.map_or(Ok(()), Err)
    }
}
