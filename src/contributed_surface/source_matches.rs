use super::*;

pub(super) fn source_matches(expected: Option<&SourceSchemaId>, source: &PaneSource) -> bool {
    match expected {
        Some(schema) => source_schema(source) == Some(schema),
        None => matches!(source, PaneSource::Fixed(SourceRef::Application)),
    }
}
