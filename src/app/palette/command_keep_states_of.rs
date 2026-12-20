use super::*;

impl CommandKeepStates {
    pub(crate) fn of(&self, label: &str) -> Option<bool> {
        self.registered
            .contains(label)
            .then(|| self.kept.contains(label))
    }
}
