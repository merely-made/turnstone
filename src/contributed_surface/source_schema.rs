use super::*;

pub(super) fn source_schema(source: &PaneSource) -> Option<&SourceSchemaId> {
    match source {
        PaneSource::Fixed(SourceRef::External { schema, .. }) => Some(schema),
        _ => None,
    }
}
