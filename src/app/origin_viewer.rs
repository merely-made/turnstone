// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::session::web_facets::web_origin;
use uuid::Uuid;

fn web_engine(id: &str) -> bool {
    use document_session_api::engine_ids::{ENGINE_GENET_SCRIPTED, ENGINE_GENET_SCRIPTED_NOVA};
    use inker::routing::*;
    matches!(
        id,
        ENGINE_GENET_LIVERY
            | ENGINE_GENET_READER
            | ENGINE_GRAFT_SERVO
            | ENGINE_SCRYING_WEB
            | ENGINE_WELD_CHROMIUM
            | ENGINE_GENET_SCRIPTED
            | ENGINE_GENET_SCRIPTED_NOVA
    )
}

impl App {
    fn selectable_origin_viewer(&self, id: &str) -> bool {
        web_engine(id)
            && self.engine_enablement.is_enabled(id)
            && self
                .engine_inventory
                .iter()
                .any(|e| e.id == id && e.availability.is_selectable())
    }

    pub(crate) fn page_or_origin_viewer(&self, member: Uuid, address: &str) -> Option<String> {
        self.browser
            .get(member)
            .and_then(|s| s.viewer_override.clone())
            .filter(|id| self.engine_enablement.is_enabled(id))
            .or_else(|| {
                let origin = web_origin(address)?;
                self.browser
                    .origin_viewers
                    .get(&origin)
                    .filter(|id| self.selectable_origin_viewer(id))
                    .cloned()
            })
    }

    pub(super) fn origin_viewer_rows(&self, rows: &mut Vec<(String, Action)>) {
        let Some((member, address)) = self.browser_command_target() else {
            return;
        };
        let Some(origin) = web_origin(&address) else {
            return;
        };
        let saved = self.browser.origin_viewers.get(&origin);
        let action = |viewer| Action::SetOriginViewer {
            member,
            origin: origin.clone(),
            viewer,
        };
        if let Some(engine) = saved {
            rows.push((
                format!(
                    "Forget {} for {origin}",
                    crate::content::engine_label(engine)
                ),
                action(None),
            ));
        }
        for engine in &self.engine_inventory {
            if self.selectable_origin_viewer(&engine.id) && Some(&engine.id) != saved {
                rows.push((
                    // The palette clips the right edge. Keep choices distinct
                    // even when a long origin fills the rest of the row.
                    format!("Always open with {}: {origin}", engine.label),
                    action(Some(engine.id.clone())),
                ));
            }
        }
        if self
            .browser
            .get(member)
            .is_some_and(|s| s.viewer_override.is_some())
        {
            rows.push((
                "Use site default for this page".into(),
                Action::SetViewerOverride {
                    member,
                    viewer: None,
                },
            ));
        }
    }

    pub(super) fn set_origin_viewer(
        &mut self,
        member: Uuid,
        origin: String,
        viewer: Option<String>,
    ) -> Vec<Effect> {
        // Palette actions may outlive the navigation that produced them.
        let Some((current, address)) = self.browser_command_target() else {
            return Vec::new();
        };
        if current != member || web_origin(&address).as_deref() != Some(origin.as_str()) {
            return Vec::new();
        }
        let old = self.page_or_origin_viewer(member, &address);
        match viewer {
            Some(id) if self.selectable_origin_viewer(&id) => {
                self.browser.origin_viewers.insert(origin, id);
            },
            Some(_) => return Vec::new(),
            None => {
                self.browser.origin_viewers.remove(&origin);
            },
        }
        if old != self.page_or_origin_viewer(member, &address)
            && self
                .browser
                .get(member)
                .is_none_or(|s| s.viewer_override.is_none())
        {
            return self.set_viewer_override(member, None);
        }
        vec![Effect::SaveSession, Effect::Redraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{EngineAvailability, EngineDescriptor, EngineFamily};
    use crate::session::web_facets::{read_web_states, write_web_states};
    use inker::routing::{ENGINE_GENET_LIVERY, ENGINE_WELD_CHROMIUM};

    #[test]
    fn site_viewer_is_a_canonical_origin_facet_and_page_choice_wins() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://EXAMPLE.test:443/a".into()));
        let (member, _) = app.browser_command_target().unwrap();
        app.engine_inventory = vec![EngineDescriptor {
            id: ENGINE_WELD_CHROMIUM.into(),
            label: "Weld".into(),
            family: EngineFamily::Surface,
            availability: EngineAvailability::Registered,
        }];
        let origin = "https://example.test";
        let mut rows = Vec::new();
        app.origin_viewer_rows(&mut rows);
        let (_, action) = rows
            .into_iter()
            .find(|(label, _)| label == "Always open with Weld: https://example.test")
            .unwrap();
        app.update(action);
        let mut store = pandect::NodeFacetStore::new();
        write_web_states(&mut store, &app.browser);
        app.browser = read_web_states(&store);
        let other = Uuid::new_v4();
        assert_eq!(
            app.page_or_origin_viewer(other, "https://example.test/b")
                .as_deref(),
            Some(ENGINE_WELD_CHROMIUM)
        );
        for address in [
            "http://example.test",
            "https://example.test:444/",
            "https://sub.example.test",
            "data:,text",
        ] {
            assert_eq!(app.page_or_origin_viewer(other, address), None);
        }
        app.browser.entry(member).viewer_override = Some(ENGINE_GENET_LIVERY.into());
        assert_eq!(
            app.page_or_origin_viewer(member, origin).as_deref(),
            Some(ENGINE_GENET_LIVERY)
        );
        app.engine_inventory.clear();
        assert_eq!(app.page_or_origin_viewer(other, origin), None);
        app.update(Action::SetOriginViewer {
            member,
            origin: origin.into(),
            viewer: None,
        });
        write_web_states(&mut store, &app.browser);
        assert!(read_web_states(&store).origin_viewers.is_empty());
        assert_eq!(
            app.page_or_origin_viewer(member, origin).as_deref(),
            Some(ENGINE_GENET_LIVERY)
        );
    }
}
