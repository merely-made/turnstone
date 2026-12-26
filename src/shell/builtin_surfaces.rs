use super::structured_source;
use crate::contributed_surface::SurfaceProviderRegistry;
use crate::zoom_dial;

pub(super) fn register(
    registry: &mut SurfaceProviderRegistry,
    structured_source: &structured_source::Reader,
    documents: &crate::document_versions::Bridge,
) -> zoom_dial::Desk {
    let dial = zoom_dial::Desk::default();
    registry
        .register_provider(
            crate::knot_document_surface::KnotDocumentProvider::default()
                .with_checkpoint_hooks(documents.hooks()),
        )
        .expect("the built-in Knot document provider is unique");
    registry
        .register_provider(structured_source::Provider::new(structured_source.clone()))
        .expect("the source block reader provider is unique");
    registry
        .register_provider(zoom_dial::Provider::new(dial.clone()))
        .expect("the zoom dial provider is unique");
    #[cfg(feature = "sky")]
    registry
        .register_provider(crate::sky_surface::SkySurfaceProvider::default())
        .expect("the built-in Sky provider is unique");
    #[cfg(feature = "inference")]
    registry
        .register_provider(
            crate::distillery_installed_surface::DistilleryInstalledProvider::default(),
        )
        .expect("the built-in Distillery installed provider is unique");
    dial
}
