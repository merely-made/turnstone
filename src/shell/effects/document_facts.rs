use super::app_document_capabilities;
use crate::content::{
    ContentFacts, ContentLane, ExtractionLineageFacts, OutlineFact, StructureFacts,
};

pub(in super::super) fn document_facts(
    engine: String,
    session: &dyn inker::DocumentSession<netrender::Scene>,
) -> ContentFacts {
    let mut report = session.inspect();
    let lineage = report
        .as_mut()
        .and_then(|report| report.lineage.take())
        .map(|lineage| ExtractionLineageFacts {
            tool: lineage.tool,
            version: lineage.version,
            selector: lineage.selector,
            score: lineage.score,
            block_count: lineage.block_count,
        });
    ContentFacts {
        engine,
        lane: ContentLane::Document,
        capabilities: app_document_capabilities(session.document_capabilities()),
        structure: report.map(|report| StructureFacts {
            title: report.title,
            headings: report.headings.len(),
            links: report.links.len(),
            outline: report
                .outline
                .into_iter()
                .map(|entry| OutlineFact {
                    depth: entry.depth,
                    role: entry.role,
                    name: entry.name,
                })
                .collect(),
        }),
        lineage,
    }
}
