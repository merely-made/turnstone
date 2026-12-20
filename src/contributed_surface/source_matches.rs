use super::*;

pub(super) fn source_matches(expected: &SourceSchemaId, source: &PaneSource) -> bool {
    source_schema(source).is_some_and(|actual| actual == expected)
}
