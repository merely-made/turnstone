use super::*;

pub(in super::super) fn lens_content_frame(
    pool: &mut pelt_core::PeltControllerPool<
        super::super::content_pool::ContentKey,
        crate::surface::SurfaceId,
        Scene,
    >,
    appearance: &crate::surface::SurfaceId,
) -> Option<pelt_core::PeltLayer<Scene>> {
    pool.frame(appearance)
}
