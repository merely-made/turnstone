use graphshell_host::page_markup::Place;
use mere::acquire::page_claims::{PageClaimDiagnostic, Syntax};

use crate::saved_sources::KeptSource;

/// A script or an element that states something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceBlock {
    pub name: String,
    pub place: Place,
}

pub(crate) struct SchemaBlock {
    pub source: KeptSource,
    pub origin: String,
    pub block: SourceBlock,
}

/// An element can state something in more than one syntax.
pub(crate) fn place_name(syntaxes: impl IntoIterator<Item = Syntax>, order: u64) -> String {
    let names: Vec<_> = syntaxes
        .into_iter()
        .map(|syntax| syntax.to_string())
        .collect();
    format!("{} at DOM position {order}", names.join(" and "))
}

pub(crate) fn diagnostic(issue: &PageClaimDiagnostic) -> String {
    format!(
        "{}: {}",
        place_name([issue.syntax], issue.order),
        issue.message
    )
}
