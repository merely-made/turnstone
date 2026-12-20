use super::*;

impl TurnstoneScryEngine {
    pub(in super::super) fn new(factory: Arc<TurnstoneScryFactory>) -> Self {
        Self { factory }
    }
}
