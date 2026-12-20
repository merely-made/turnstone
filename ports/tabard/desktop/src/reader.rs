use std::{cell::RefCell, rc::Rc};

use cambium_genet_winit_host::SceneProducer;
use cambium_rootstock::{ProducerRole, ProducerSemantics};
use tabard_workshop::{PreviewScene, ReaderSpecimen};

pub const READER_RASTER_KEY: u64 = 0x7461_6261_7264_7264;
pub const STYLESHEET_RASTER_KEY: u64 = 0x7461_6261_7264_6373;

pub type ReaderProducer = SceneProducer<ReaderSpecimen>;
pub type ScenePreviewProducer<T> = SceneProducer<T>;

pub fn scene_producer<T: PreviewScene>(
    preview: Rc<RefCell<T>>,
    raster_key: u64,
) -> SceneProducer<T> {
    SceneProducer::new_checked(preview, raster_key, T::try_frame, T::revision, |source| {
        Some(ProducerSemantics {
            role: Some(ProducerRole::Image),
            name: Some(source.accessible_name().to_owned()),
            children: Vec::new(),
        })
    })
}
