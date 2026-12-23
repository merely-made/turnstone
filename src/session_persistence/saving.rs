use super::*;
use pandect::graph_placement::PlacementProfile;
use pandect::session_graph_store::GRAPH_FILE;
use std::sync::Arc;

const OPERATIONS: &str = "mere.alembic.";

impl SessionPersistence<PlacementProfile> {
    pub(crate) fn next_order(&self, directory: &Path) -> io::Result<u64> {
        self.authority(directory).map(|(_, lease)| lease.next_order())
    }

    pub(crate) fn save_graph(&self, directory: &Path, graph: &Graph) -> io::Result<()> {
        let order = self.next_order(directory)?;
        self.write_graph(directory, Arc::new(graph.clone()), order)
    }

    pub(crate) fn write_graph(
        &self,
        directory: &Path,
        graph: Arc<Graph>,
        order: u64,
    ) -> io::Result<()> {
        let (placement, lease) = self.authority(directory)?;
        let mut written = lease.written();
        if order <= written.graph {
            return Ok(());
        }
        let path = directory.join(GRAPH_FILE);
        if require_complete_file(&path)? {
            let before = match written.take_kept(directory) {
                Some(kept) => kept,
                None => Arc::new(read_graph(directory)?),
            };
            keep_operations(&before, &graph)?;
        }
        if order > written.facets {
            pandect::save_node_facets(directory, graph.facets())?;
            written.facets = order;
        }
        crate::session_graph_file::save_profiled(&path, &graph, placement)?;
        written.graph = order;
        written.keep(directory, graph);
        Ok(())
    }

    pub(crate) fn write_facets(
        &self,
        directory: &Path,
        facets: &pandect::NodeFacetStore,
        order: u64,
    ) -> io::Result<()> {
        let mut written = self.authority(directory)?.1.written();
        if order <= written.facets {
            return Ok(());
        }
        let kept = written.take_kept(directory);
        pandect::save_node_facets(directory, facets)?;
        written.facets = order;
        if let Some(graph) = kept {
            written.keep(directory, graph);
        }
        Ok(())
    }
}

fn read_graph(directory: &Path) -> io::Result<Graph> {
    let input = crate::session_graph_file::load_profiled_snapshot(&directory.join(GRAPH_FILE))
        .map_err(io::Error::other)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "session graph disappeared"))?;
    let mut graph = crate::materialize_snapshot(&input.snapshot, input.placement)
        .map_err(io::Error::other)?;
    let facets = pandect::load_node_facets(directory)
        .map_err(io::Error::other)?
        .unwrap_or_default();
    graph.overlay_facets(facets).map_err(io::Error::other)?;
    Ok(graph)
}

fn keep_operations(before: &Graph, after: &Graph) -> io::Result<()> {
    let whole = |graph: &Graph| graph.known_coverage().limits.is_empty();
    let holds_operations = before.resource_facets().iter().any(|(_, facets)| {
        facets
            .iter()
            .any(|(facet, _)| facet.as_str().starts_with(OPERATIONS))
    });
    if whole(before) && whole(after) && !holds_operations {
        return Ok(());
    }
    athanor::workshop_destination::preserve_graph_operations(before, after)
        .map_err(io::Error::other)
}

#[cfg(test)]
#[path = "saving_tests.rs"]
mod tests;
