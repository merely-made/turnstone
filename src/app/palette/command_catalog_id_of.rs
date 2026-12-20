use super::*;

impl CommandCatalog {
    pub(crate) fn id_of(&self, label: &str) -> Option<&str> {
        self.ids.get(label).map(String::as_str)
    }

    pub(crate) fn action(&self, id: &str) -> Option<&Action> {
        self.actions.get(id)
    }
}
