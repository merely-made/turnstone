use std::path::{Path, PathBuf};

use crate::panes::{FrisketLayout, SessionId};
use crate::place::{PlaceBindingError, PlaceBindingV1};
use image::ImageEncoder;
use crate::panes::store as frisket_store;
use kernel::graph::Graph;
use pandect::session_graph_store;
use crate::session::manifest_store::{ManifestStore};
use sceno::Score;

const CURRENT_SESSION_FILE: &str = "current_session";

const PROJECTION_SCORE_FILE: &str = "projection-score.json";
const VIEW_INTENT_FILE: &str = "view-intent.json";
pub const PLACE_FILE: &str = "place.json";
pub const PLACE_COLLECTION_FILE: &str = "place-collection.json";
pub const PLACE_LEFT_FILE: &str = "place-left.json";

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceCollectionSidecar {
    version: u32,
    #[serde(deserialize_with = "required_collection_selection")]
    selection: Option<crate::place::PlaceCollectionVersion>,
}

#[derive(Debug)]
pub enum PlaceSidecarError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Binding(PlaceBindingError),
    UnsupportedVersion(u16),
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceLeftMarkerV1 {
    version: u16,
    graph_nodes: usize,
    chat_messages: usize,
    members: usize,
}

const PLACE_LEFT_MARKER_VERSION: u16 = 1;

pub(crate) struct LoadedSessionGraph {
    pub graph: Graph,
    pub placement: Option<pandect::graph_placement::PlacementProfile>,
}

const WORKBENCH_FILE: &str = "workbench.json";

#[cfg(test)]
#[path = "session/tests.rs"]
mod tests;

#[path = "session/recent_visited_urls.rs"]
mod recent_visited_urls;
pub(crate) use recent_visited_urls::{first_in_order, recent_visited_urls};
#[path = "session/copy_session_component.rs"]
mod copy_session_component;
pub(crate) use copy_session_component::copy_session_component;
#[path = "session/default_turnstone_root.rs"]
mod default_turnstone_root;
pub use default_turnstone_root::default_turnstone_root;
#[path = "session/sessions_root.rs"]
mod sessions_root;
pub use sessions_root::sessions_root;
#[path = "session/session_dir.rs"]
mod session_dir;
pub use session_dir::session_dir;
#[path = "session/record_current_session.rs"]
mod record_current_session;
pub use record_current_session::record_current_session;
#[path = "session/pick_session.rs"]
mod pick_session;
pub use pick_session::pick_session;
#[path = "session/load_manifests.rs"]
mod load_manifests;
pub use load_manifests::load_manifests;
#[path = "session/required_collection_selection.rs"]
mod required_collection_selection;
use required_collection_selection::required_collection_selection;
#[path = "session/load_place_collection.rs"]
mod load_place_collection;
pub(crate) use load_place_collection::load_place_collection;
#[path = "session/save_place_collection.rs"]
mod save_place_collection;
pub(crate) use save_place_collection::save_place_collection;
#[path = "session/impl_from_place_binding_error_for.rs"]
mod impl_from_place_binding_error_for;
#[path = "session/impl_from_serde_json_error_for.rs"]
mod impl_from_serde_json_error_for;
#[path = "session/impl_from_std_io_error_for.rs"]
mod impl_from_std_io_error_for;
#[path = "session/impl_std_error_error_for_place.rs"]
mod impl_std_error_error_for_place;
#[path = "session/impl_std_fmt_display_for_place.rs"]
mod impl_std_fmt_display_for_place;
#[path = "session/place_binding_path.rs"]
mod place_binding_path;
pub use place_binding_path::place_binding_path;
#[path = "session/save_place_binding.rs"]
mod save_place_binding;
pub use save_place_binding::save_place_binding;
#[path = "session/update_place_binding.rs"]
mod update_place_binding;
pub use update_place_binding::update_place_binding;
#[cfg(test)]
#[path = "session/remove_place_binding.rs"]
mod remove_place_binding;
#[cfg(test)]
pub use remove_place_binding::remove_place_binding;
#[path = "session/load_place_binding.rs"]
mod load_place_binding;
pub use load_place_binding::load_place_binding;
#[path = "session/mark_place_left.rs"]
mod mark_place_left;
pub use mark_place_left::mark_place_left;
#[path = "session/load_place_left.rs"]
mod load_place_left;
pub use load_place_left::load_place_left;
#[path = "session/clear_place_left.rs"]
mod clear_place_left;
pub use clear_place_left::clear_place_left;
#[path = "session/projection_score_path.rs"]
mod projection_score_path;
pub use projection_score_path::projection_score_path;
#[path = "session/save_projection_score.rs"]
mod save_projection_score;
pub use save_projection_score::save_projection_score;
#[path = "session/load_projection_score.rs"]
mod load_projection_score;
pub use load_projection_score::load_projection_score;
#[path = "session/view_intent_path.rs"]
mod view_intent_path;
pub use view_intent_path::view_intent_path;
#[path = "session/flat_layout_refusal.rs"]
mod flat_layout_refusal;
pub use flat_layout_refusal::flat_layout_refusal;
#[path = "session/app_local_identity_refusal.rs"]
mod app_local_identity_refusal;
pub use app_local_identity_refusal::app_local_identity_refusal;
#[cfg(test)]
#[path = "session/try_load_session_graph.rs"]
mod try_load_session_graph;
#[cfg(test)]
pub(crate) use try_load_session_graph::try_load_session_graph;
#[path = "session/try_load_session_graph_locked.rs"]
mod try_load_session_graph_locked;
pub(crate) use try_load_session_graph_locked::try_load_session_graph_locked;
#[cfg(test)]
#[path = "session/load_session_graph.rs"]
mod load_session_graph;
#[cfg(test)]
pub use load_session_graph::load_session_graph;
#[path = "session/encode_rgba_png.rs"]
mod encode_rgba_png;
pub(crate) use encode_rgba_png::encode_rgba_png;
#[path = "session/save_session_graph.rs"]
#[cfg(test)]
mod save_session_graph;
#[cfg(test)]
pub(crate) use save_session_graph::save_session_graph;
#[path = "session/images_dir.rs"]
mod images_dir;
use images_dir::images_dir;
#[path = "session/save_image_blob.rs"]
mod save_image_blob;
pub use save_image_blob::save_image_blob;
#[path = "session/try_save_image_blob.rs"]
mod try_save_image_blob;
use try_save_image_blob::try_save_image_blob;
#[path = "session/load_image_blob.rs"]
mod load_image_blob;
pub use load_image_blob::load_image_blob;
#[path = "session/unused_images.rs"]
mod unused_images;
pub use unused_images::{drop_images, unused_images};
#[cfg(test)]
#[path = "session/load_node_facets.rs"]
mod load_node_facets;
#[cfg(test)]
pub use load_node_facets::load_node_facets;
#[cfg(test)]
#[path = "session/save_node_facets.rs"]
mod save_node_facets;
#[cfg(test)]
pub use save_node_facets::save_node_facets;
#[cfg(test)]
#[path = "session/load_frisket_layout.rs"]
mod load_frisket_layout;
#[cfg(test)]
pub use load_frisket_layout::load_frisket_layout;
#[cfg(test)]
#[path = "session/save_frisket_layout.rs"]
mod save_frisket_layout;
#[cfg(test)]
pub use save_frisket_layout::save_frisket_layout;
#[path = "session/save_lens_spaces.rs"]
mod save_lens_spaces;
pub use save_lens_spaces::save_lens_spaces;
#[path = "session/load_lens_spaces.rs"]
mod load_lens_spaces;
pub use load_lens_spaces::load_lens_spaces;
#[path = "session/save_workbench.rs"]
mod save_workbench;
pub use save_workbench::save_workbench;
#[path = "session/load_workbench.rs"]
mod load_workbench;
pub use load_workbench::load_workbench;
#[path = "session/browser_node_state.rs"]
pub mod browser_node_state;
#[path = "session/manifest_store.rs"]
pub mod manifest_store;
#[path = "session/site_settings.rs"]
pub mod site_settings;
#[path = "session/web_facets.rs"]
pub mod web_facets;
