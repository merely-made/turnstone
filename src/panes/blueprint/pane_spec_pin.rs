use super::*;

impl PaneSpec {
    pub fn pin(&mut self, source: SourceRef) {
        self.source = PaneSource::Fixed(source);
        self.context = ContextBinding::Own;
    }
}
