pub(crate) trait NodeSurfaces {
    fn surface_mut(&mut self, node: &uuid::Uuid) -> Option<&mut dyn inker::SurfaceProducer>;
    fn has_surface(&self, node: &uuid::Uuid) -> bool;
    fn has_document(&self, node: &uuid::Uuid) -> bool;
    fn surfaces_mut(
        &mut self,
    ) -> impl Iterator<Item = (uuid::Uuid, &mut dyn inker::SurfaceProducer)>;
    fn surface_count(&self) -> usize;
}
