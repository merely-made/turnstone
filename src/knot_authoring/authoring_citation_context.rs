use super::*;

pub(super) struct CachedCitationInventory {
    revision: blake3::Hash,
    parsed: Result<crate::knot_saved_citations::Inventory, String>,
}

impl CachedCitationInventory {
    pub(super) fn parse(source: &str, revision: blake3::Hash) -> Self {
        Self {
            revision,
            parsed: crate::knot_saved_citations::inventory_at_revision(source, revision),
        }
    }

    pub(super) fn parse_with_context(
        source: &str,
        revision: blake3::Hash,
        context: Option<&(knot::KnotClipCitationIndex, String)>,
    ) -> Self {
        let Some((index, address)) = context else {
            return Self::parse(source, revision);
        };
        Self {
            revision,
            parsed: index.citations(address, source).and_then(|context| {
                crate::knot_saved_citations::inventory_with_context(source, revision, context)
            }),
        }
    }
}

impl AuthoringState {
    pub(super) fn with_citation_inventory<T>(
        &self,
        read: impl FnOnce(blake3::Hash, Result<&crate::knot_saved_citations::Inventory, &str>) -> T,
    ) -> T {
        let source = self.editor.source();
        let revision = blake3::hash(source.as_bytes());
        let mut cached = self.citation_inventory.borrow_mut();
        if cached.revision != revision {
            *cached = CachedCitationInventory::parse_with_context(
                source,
                revision,
                self.citation_context.as_ref(),
            );
        }
        read(revision, cached.parsed.as_ref().map_err(String::as_str))
    }
}
