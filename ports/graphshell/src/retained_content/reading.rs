use super::*;

impl ContentSlot {
    pub fn cue_surface_mut(
        &mut self,
    ) -> inker::webcue::Result<&mut inker::cue::SessionSurface<Scene>> {
        self.content
            .document_mut()
            .map(|controller| controller.cue_surface_mut())
            .ok_or_else(|| inker::webcue::Error::Unsupported("retained document required".into()))
    }
    pub fn part_session(&self) -> Option<&dyn inker::DocumentSession<Scene>> {
        Some(self.content.document()?.session())
    }
    pub fn reveal_part<T>(
        &mut self,
        reveal: impl FnOnce(&mut dyn inker::DocumentSession<Scene>) -> Result<T, String>,
    ) -> Result<T, String> {
        let session = self
            .content
            .document_mut()
            .ok_or("Open the document in Read")?
            .session_mut();
        let result = reveal(session);
        self.revision = self.revision.wrapping_add(1);
        result
    }
    pub fn has_document_find(&self) -> bool {
        self.content.document().is_some_and(|controller| {
            matches!(
                controller.session().document_capabilities().find_in_page,
                inker::DocumentCapabilityStatus::Supported
                    | inker::DocumentCapabilityStatus::Partial { .. }
            )
        })
    }
    pub fn has_reading_controls(&self) -> bool {
        self.content.document().is_some_and(|controller| {
            let session = controller.session().as_any_ref();
            session.is::<mere_document_lanes::ReaderDocumentSession>()
                || session.is::<mere_document_lanes::SmolwebDocumentSession>()
        })
    }
    pub fn reading_excerpt(&self) -> Option<String> {
        let session = self.content.document()?.session().as_any_ref();
        let document = session
            .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
            .map(|r| r.source_document())
            .or_else(|| {
                session
                    .downcast_ref::<mere_document_lanes::SmolwebDocumentSession>()
                    .map(|d| d.document().source_document())
            })?;
        mere_document_lanes::reading_excerpt(&document)
    }
    pub fn reading_anchor(&self) -> Option<tabard::ReadingAnchor> {
        let session = self.content.document()?.session().as_any_ref();
        session
            .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
            .and_then(|r| r.reading_anchor())
            .or_else(|| {
                session
                    .downcast_ref::<mere_document_lanes::SmolwebDocumentSession>()
                    .and_then(|d| d.document().reading_anchor())
            })
            .map(anchor_from_lanes)
    }
    pub fn restore_reading_anchor(&mut self, anchor: tabard::ReadingAnchor) {
        if let Some(controller) = self.content.document_mut() {
            let session = controller.session_mut().as_any();
            let anchor = anchor_to_lanes(anchor);
            if let Some(reader) =
                session.downcast_mut::<mere_document_lanes::ReaderDocumentSession>()
            {
                reader.restore_reading_anchor(anchor);
            } else if let Some(doc) =
                session.downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
            {
                doc.document_mut().restore_reading_anchor(anchor);
            }
        }
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn reading_preferences(
        &mut self,
        value: tabard::ReadingPreferences,
    ) -> Result<bool, String> {
        let value = mere_document_lanes::ReadingPreferences {
            text_size: value.text_size,
            column_em: value.column_em,
        };
        let session = self
            .content
            .document_mut()
            .ok_or("No retained document")?
            .session_mut()
            .as_any();
        let changed = if let Some(reader) =
            session.downcast_mut::<mere_document_lanes::ReaderDocumentSession>()
        {
            reader.set_reading_preferences(value)?
        } else if let Some(doc) =
            session.downcast_mut::<mere_document_lanes::SmolwebDocumentSession>()
        {
            doc.document_mut().set_reading_preferences(value)?
        } else {
            return Err("This engine does not expose reading typography".into());
        };
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        Ok(changed)
    }
    pub fn find(
        &mut self,
        query: &str,
        step: Option<inker::DocumentFindDirection>,
    ) -> Result<inker::DocumentFindState, String> {
        let session = self
            .content
            .document_mut()
            .ok_or("No retained document")?
            .session_mut();
        let result = match step {
            Some(direction) => session.document_find_step(direction),
            None => session.document_find(&inker::DocumentFindQuery::new(query)),
        };
        self.revision = self.revision.wrapping_add(1);
        result.map_err(|e| e.to_string())
    }
    pub fn clear_find(&mut self) {
        if let Some(controller) = self.content.document_mut() {
            let _ = controller.session_mut().clear_document_find();
        }
        self.revision = self.revision.wrapping_add(1);
    }
}
