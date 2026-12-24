use crate::session_persistence::SessionPersistence;
use kernel::graph::Graph;
use pandect::NodeFacetStore;
use pandect::graph_placement::PlacementProfile;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct SessionSave {
    persistence: SessionPersistence<PlacementProfile>,
    directory: PathBuf,
    order: u64,
    contents: Contents,
}

enum Contents {
    Graph(Arc<Graph>),
    Facets(NodeFacetStore),
}

impl SessionSave {
    pub(crate) fn graph(
        persistence: &SessionPersistence<PlacementProfile>,
        directory: PathBuf,
        graph: Arc<Graph>,
    ) -> io::Result<Self> {
        Self::new(persistence, directory, Contents::Graph(graph))
    }

    pub(crate) fn facets(
        persistence: &SessionPersistence<PlacementProfile>,
        directory: PathBuf,
        facets: NodeFacetStore,
    ) -> io::Result<Self> {
        Self::new(persistence, directory, Contents::Facets(facets))
    }

    fn new(
        persistence: &SessionPersistence<PlacementProfile>,
        directory: PathBuf,
        contents: Contents,
    ) -> io::Result<Self> {
        Ok(Self {
            order: persistence.next_order(&directory)?,
            persistence: persistence.clone(),
            directory,
            contents,
        })
    }

    pub(crate) fn directory(&self) -> &Path {
        &self.directory
    }

    pub(crate) fn written_graph(&self) -> Option<Arc<Graph>> {
        match &self.contents {
            Contents::Graph(graph) => Some(graph.clone()),
            Contents::Facets(_) => None,
        }
    }

    pub(crate) fn write(self) -> io::Result<Vec<String>> {
        let Self {
            persistence,
            directory,
            order,
            contents,
        } = self;
        match contents {
            Contents::Graph(graph) => {
                persistence.write_graph(&directory, graph.clone(), order)?;
                Ok(crate::session::unused_images(&directory, &graph))
            },
            Contents::Facets(facets) => {
                persistence.write_facets(&directory, &facets, order)?;
                Ok(Vec::new())
            },
        }
    }
}

#[cfg(test)]
#[path = "session_save_tests.rs"]
mod tests;
