//! Observe an already-open page. No navigation, script evaluation, layout pass,
//! or resource request is needed to publish the live tree.
use super::{NodeSessions, Shell};
use crate::document_parts::observation::{boxes, observe};
use chirograph::document::{Edition, Reading};
use uuid::Uuid;

impl Shell {
    pub(super) fn observed_scroll(&mut self, member: Uuid) -> Option<[f64; 2]> {
        let session = self.content_sessions.session_mut(&member)?;
        let position = |frame: genet_livery::authoring::AuthoringGeometry<
            '_,
            genet_scripted_dom::ScriptedDom,
        >| { [f64::from(frame.scroll.0), f64::from(frame.scroll.1)] };
        if let Some(session) = session
            .as_any_ref()
            .downcast_ref::<genet_documents::LiveryDocumentSession>()
        {
            return session.document().with_authoring_geometry(position);
        }
        #[cfg(feature = "scripted-webgl")]
        {
            macro_rules! scripted {
                ($engine:ty) => {
                    if let Some(session) = session
                        .as_any()
                        .downcast_mut::<genet_documents::ScriptedDocumentSession<$engine>>()
                    {
                        return session.document_mut().with_authoring_geometry(position);
                    }
                };
            }
            scripted!(script_engine_boa::BoaEngine);
            #[cfg(target_pointer_width = "64")]
            scripted!(script_engine_nova::NovaEngine);
        }
        None
    }

    pub(super) fn observed_parts(
        &mut self,
        member: Uuid,
        address: &str,
    ) -> Result<Option<Reading>, String> {
        let Some(identity) = self
            .content_sessions
            .get(&member)
            .and_then(|page| page.session_identity())
        else {
            return Ok(None);
        };
        let admission = self.content_sessions.admission(member);
        let Some(session) = self.content_sessions.session_mut(&member) else {
            return Ok(None);
        };
        let mut edition = Edition::new(
            "turnstone",
            address,
            format!("{member}:{admission:?}:{}", identity.instance_id),
            "genet.observed/1",
        );
        edition.generation = Some(identity.generation);
        if let Some(session) = session
            .as_any_ref()
            .downcast_ref::<genet_documents::LiveryDocumentSession>()
        {
            let doc = session.document();
            return observe(
                edition,
                session.address(),
                doc.dom(),
                doc.with_authoring_geometry(boxes),
            )
            .map(Some);
        }
        #[cfg(feature = "scripted-webgl")]
        {
            // The engine exposes its document by mutable borrow. Reborrow it
            // immutably here, including while inspecting the retained frame.
            macro_rules! scripted {
                ($engine:ty) => {
                    if let Some(session) = session
                        .as_any()
                        .downcast_mut::<genet_documents::ScriptedDocumentSession<$engine>>()
                    {
                        let doc = &*session.document_mut();
                        let fragments = doc.with_authoring_geometry(boxes);
                        let live_address = doc.current_document_address();
                        return doc
                            .with_dom(|dom| observe(edition, &live_address, dom, fragments))
                            .map(Some);
                    }
                };
            }
            scripted!(script_engine_boa::BoaEngine);
            #[cfg(target_pointer_width = "64")]
            scripted!(script_engine_nova::NovaEngine);
        }
        Ok(None)
    }
}
