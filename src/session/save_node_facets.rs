use super::*;

pub fn save_node_facets(data_root: &Path, facets: &pandect::NodeFacetStore) {
    if let Err(err) = pandect::save_node_facets(data_root, facets) {
        tracing::warn!(%err, "failed to persist the facet store");
    }
}
