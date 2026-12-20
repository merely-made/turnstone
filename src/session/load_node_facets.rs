use super::*;

pub fn load_node_facets(data_root: &Path) -> Option<pandect::NodeFacetStore> {
    match pandect::load_node_facets(data_root) {
        Ok(facets) => facets,
        Err(err) => {
            tracing::warn!(%err, "failed to load the facet store; starting empty");
            None
        },
    }
}
