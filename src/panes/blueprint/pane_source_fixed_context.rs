use super::*;

impl PaneSource {
    pub fn fixed_context(&self) -> Option<PaneContext> {
        match self {
            Self::Fixed(source) => Some(source.context()),
            Self::FromContext(_) => None,
        }
    }
}
