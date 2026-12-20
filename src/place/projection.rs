use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedNode {
    pub id: String,
    pub address: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedGraph {
    pub nodes: Vec<SharedNode>,
}

impl SharedGraph {
    #[cfg(feature = "peers")]
    pub(crate) fn from_projection(projection: &commons::CommonsProjection) -> Self {
        let mut nodes: Vec<SharedNode> = projection
            .graph
            .graph()
            .nodes()
            .map(|(_, container)| SharedNode {
                id: container.id.clone(),
                address: container
                    .addresses
                    .first()
                    .map(|address| address.as_str().to_string())
                    .unwrap_or_default(),
            })
            .collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        Self { nodes }
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        self.nodes
            .iter()
            .map(|node| node.address.as_str())
            .filter(|address| !address.is_empty())
    }
}
