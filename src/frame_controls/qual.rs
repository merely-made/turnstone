use super::*;

pub(super) fn qual(name: &str) -> QualName {
    QualName::new(None, Namespace::default(), LocalName::from(name))
}
