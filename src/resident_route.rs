//! Turnstone's introduction to the resident for private application routes.
use knot_versions::resident::App;
#[cfg(feature = "authoring")]
pub(crate) use knot_versions::resident::ResidentRoute;

pub(crate) fn app() -> App {
    App {
        id: crate::identity::CUSTODY_APP.into(),
        declaration: crate::identity::app_declaration(),
    }
}
