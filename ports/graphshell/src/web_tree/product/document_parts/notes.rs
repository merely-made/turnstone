use super::*;
use turnstone::document_parts::citation::{Citation, Note};
impl SavedProduct {
    pub(in crate::web_tree) fn save_note(
        &mut self,
        note: &Note,
        quote: Option<Citation>,
        prose: Option<String>,
    ) -> Result<(), String> {
        self.view_only()?;
        if self.saving || self.following() || self.pending_operation.is_some() {
            return Err("Private graph busy · finish the pending change first".into());
        }
        let owner = self.retained_scope().ok_or("Personal graph unavailable")?;
        let app = self.app.as_mut().ok_or("Personal graph unavailable")?;
        app.host
            .mutate_product_graph(|graph| note.change(graph, &owner, quote, prose))
            .map_err(|e| e.to_string())??;
        self.persist_operation();
        Ok(())
    }
}
