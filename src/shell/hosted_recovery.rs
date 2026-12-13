// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::{NodeSurfaces, Shell};

/// Native factories bind a device at registration. Discard them even if the
/// last tab was closed before loss. Keep the device-free process identities
/// and bind lazily on a user-initiated reload, never replay a form or URL.
impl Shell {
    pub(super) fn retire_hosted_device(&mut self) {
        let nodes: Vec<_> = self
            .content_sessions
            .iter()
            .filter_map(|(node, content)| {
                (self.content_sessions.has_surface(node)
                    && is_hosted_engine(&content.route().decision.engine_id))
                .then_some(*node)
            })
            .collect();
        let registered = self.surface_engines.engine_ids().any(is_hosted_engine);
        if nodes.is_empty() && !registered {
            return;
        }
        for node in nodes {
            self.retire_failed_page(node, "Graphics device lost. Reload this page to reopen it.");
        }
        #[cfg(all(
            feature = "servo",
            any(windows, target_os = "macos", target_os = "linux")
        ))]
        if let Some(factory) = self.servo_factory.take() {
            self.servo_recovery = Some(factory.recovery_handle());
        }
        #[cfg(all(feature = "scry", windows))]
        {
            self.scry_factory = None;
            self.scry_frame_importers.clear();
        }
        #[cfg(any(
            all(feature = "weld", target_os = "macos"),
            all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
        ))]
        self.surface_frames.clear();
        // This is the dedicated on-demand registry. Pelt's document registry
        // and the separately managed scripted WebGL device stay untouched.
        self.surface_engines = inker::SurfaceEngineRegistry::new();
        self.publish_engine_inventory();
    }

    pub(super) fn retire_failed_page(&mut self, node: uuid::Uuid, reason: &str) {
        self.run_effects(vec![crate::action::Effect::CloseContent { node }]);
        let effects = self.app.apply_update(crate::action::Update::ContentFailed {
            node,
            error: reason.into(),
        });
        self.run_effects(effects);
    }
}

fn is_hosted_engine(engine: &str) -> bool {
    matches!(
        engine,
        inker::routing::ENGINE_WELD_CHROMIUM
            | inker::routing::ENGINE_SCRYING_WEB
            | inker::routing::ENGINE_GRAFT_SERVO
    )
}

#[test]
fn device_loss_includes_all_native_factories_but_not_the_livery_lane() {
    use inker::routing::*;
    for id in [ENGINE_WELD_CHROMIUM, ENGINE_SCRYING_WEB, ENGINE_GRAFT_SERVO] {
        assert!(is_hosted_engine(id));
    }
    assert!(!is_hosted_engine(ENGINE_GENET_LIVERY));
}

#[test]
fn failed_native_content_only_respawns_on_explicit_reload() {
    use crate::action::{Action, Effect, Update};
    use crate::content::{ContentFacts, ContentLane};
    let mut app = crate::app::App::test_stub();
    app.update(Action::OpenAddress("https://example.test/".into()));
    let (node, url) = app.browser_command_target().unwrap();
    app.content.note_live(
        node,
        Some(ContentFacts {
            engine: inker::routing::ENGINE_WELD_CHROMIUM.into(),
            lane: ContentLane::Surface,
            capabilities: Default::default(),
            structure: None,
            lineage: None,
        }),
    );
    assert!(app.node_uses_web_surface(node));
    let lost = app.apply_update(Update::ContentFailed {
        node,
        error: "Graphics device lost".into(),
    });
    assert_eq!(lost, vec![Effect::Redraw]);
    assert!(!app.node_uses_web_surface(node));
    let retry = app.update(Action::Reload);
    assert!(retry.contains(&Effect::SpawnContent { node, url }));
    assert!(
        !retry
            .iter()
            .any(|e| matches!(e, Effect::ControlContent { .. }))
    );
}
