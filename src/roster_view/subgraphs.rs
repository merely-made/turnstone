use super::SubgraphIndex;
use mere_view::subgraph::SUBGRAPHS_FILE;
use std::path::Path;

impl SubgraphIndex {
    pub(crate) fn open(dir: &Path) -> Self {
        let read = match std::fs::read(dir.join(SUBGRAPHS_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Err(e) => Err(e.to_string()),
        };
        Self::from_sessions(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cartography::canvas::Canvas;

    #[test]
    fn a_broken_index_is_not_a_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SUBGRAPHS_FILE);
        std::fs::write(&path, b"broken").unwrap();
        let canvas = Canvas::new();
        assert_eq!(SubgraphIndex::open(dir.path()).rows(&canvas)[0].count, None);
        assert_eq!(SubgraphIndex::default().rows(&canvas)[0].count, Some(0));
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
    }
}
