#![forbid(unsafe_code)]

pub mod beside;
pub mod combine;
pub mod records;

use kernel::graph::Graph;
use mere_records::keyed::Vocabulary;
use periplus::FacetId;

pub use combine::{Combined, Side, about, combine, incoming, outgoing, settle};
pub use mere_records::keyed::{Conflict, Merging, Records};
pub use records::Browsing;

pub const DOMAIN: &str = "browsing";
pub const VOCABULARY: Vocabulary = Vocabulary {
    prefix: "mere://browsing/turnstone/",
    class: "https://mere.computer/ns/browsing#SessionRecord",
    body: "https://mere.computer/ns/browsing#record",
};

pub const DEVICE_FACETS: [&str; 8] = [
    "graphshell.saved-scene/v2",
    "graphshell.saved-scene/v3",
    "graphshell.saved-scene/v4",
    "web.content",
    "web.form_draft",
    "web.cookies",
    "capture.source-requests/v1",
    "download.response",
];
pub const SAVED_SOURCES: &str = "capture.source-annotations/v1";
pub const MAX_VALUE_BYTES: usize = 512 * 1024;

fn is_device_facet(facet: &str) -> bool {
    DEVICE_FACETS.contains(&facet)
}

pub fn shared_part(graph: &Graph) -> Result<Graph, String> {
    let mut facets = graph.facets().clone();
    let held: Vec<_> = facets
        .iter()
        .flat_map(|(id, held)| held.iter().map(move |(facet, value)| (*id, facet, value)))
        .filter(|(_, facet, value)| {
            is_device_facet(facet.as_str()) || size(value) > MAX_VALUE_BYTES
        })
        .map(|(id, facet, _)| (id, facet.clone()))
        .collect();
    let mut shared = graph.clone();
    for (id, facet) in held {
        facets.remove(&id, &facet);
    }
    shared
        .install_facets(facets)
        .map_err(|error| format!("facets: {error:?}"))?;
    Ok(shared)
}

pub fn validate(graph: &Graph) -> Result<(), String> {
    for facet in DEVICE_FACETS.map(FacetId::new) {
        if graph.facets().iter().any(|(_, held)| held.has(&facet)) {
            return Err(format!("{} stays on its own device", facet.as_str()));
        }
    }
    for (id, held) in graph.facets().iter() {
        if let Some((facet, _)) = held.iter().find(|(_, value)| size(value) > MAX_VALUE_BYTES) {
            return Err(format!("{} on {id} is too large to share", facet.as_str()));
        }
    }
    records::validate(&VOCABULARY.read(graph)?)
}

fn size(value: &serde_json::Value) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, value).map_or(usize::MAX, |()| count.0)
}

#[cfg(test)]
mod tests;
