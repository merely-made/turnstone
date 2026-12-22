use inker::routing::{
    EngineRouteDecision, EngineRoutePolicy, EngineRouteRequest, EngineRouteRule, SurfaceContractMode,
};

pub const ENGINE_GRAPHSHELL_INTERNAL: &str = "graphshell.internal";

pub const ENGINE_LINKED_DATA_INGEST: &str = "linked-data.ingest";

#[cfg(test)]
pub fn is_graph_contribution_route(engine_id: &str) -> bool {
    engine_id == ENGINE_LINKED_DATA_INGEST
}

pub(crate) fn route_for_enabled_engines(
    policy: &EngineRoutePolicy,
    request: &EngineRouteRequest,
    enablement: &crate::engine_enablement::EngineEnableSet,
) -> EngineRouteDecision {
    policy.route_filtered(request, |id| enablement.is_enabled(id))
}

pub fn route_policy() -> EngineRoutePolicy {
    let mut policy = EngineRoutePolicy::default();
    policy.rules.push(EngineRouteRule::new(
        ["about", "graphshell", "mere"],
        ENGINE_GRAPHSHELL_INTERNAL,
        SurfaceContractMode::Headless,
    ));
    policy.rules.push(EngineRouteRule::content_type(
        ["application/ld+json"],
        ENGINE_LINKED_DATA_INGEST,
        SurfaceContractMode::Headless,
    ));
    policy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(address: &str) -> inker::routing::EngineRouteRequest {
        inker::routing::EngineRouteRequest {
            workspace_id: inker::routing::WorkspaceRouteId::new("main"),
            view: None,
            node: None,
            address: address.to_string(),
            content_type: None,
            pinned_engine: None,
        }
    }

    #[test]
    fn policy_routes_internal_addresses_headless() {
        let decision = route_policy().route(&request("graphshell://settings"));

        assert_eq!(decision.engine_id, ENGINE_GRAPHSHELL_INTERNAL);
        assert_eq!(
            decision.surface_contract.mode,
            SurfaceContractMode::Headless
        );
    }

    #[test]
    fn ld_json_routes_to_graph_contribution_ingest() {
        let mut request = request("https://example.test/data");
        request.content_type = Some("application/ld+json".to_string());
        let decision = route_policy().route(&request);

        assert_eq!(decision.engine_id, ENGINE_LINKED_DATA_INGEST);
        assert_eq!(
            decision.surface_contract.mode,
            SurfaceContractMode::Headless
        );
        assert!(is_graph_contribution_route(&decision.engine_id));
        assert!(!is_graph_contribution_route(
            inker::routing::ENGINE_GENET_WEB
        ));
    }

    #[test]
    fn engine_rules_still_route_beneath_the_app_layer() {
        let decision = route_policy().route(&request("gemini://example.test"));
        assert_eq!(decision.engine_id, inker::routing::ENGINE_NEMATIC_GEMTEXT);
    }

    #[test]
    fn engine_setting_skips_a_disabled_pin_and_preserves_the_viewer_row() {
        use inker::routing::{ENGINE_GENET_LIVERY, ENGINE_GENET_READER};

        let mut app = crate::app::App::test_stub();
        let mut request = request("https://example.test");
        request.pinned_engine = Some(ENGINE_GENET_READER.into());
        let policy = super::super::standard_route_policy();
        assert_eq!(policy.route(&request).engine_id, ENGINE_GENET_READER);

        let settings = pandect::ApplicationSettings {
            disabled_engines: vec![
                ENGINE_GENET_READER.into(),
                ENGINE_GRAPHSHELL_INTERNAL.into(),
            ],
            ..Default::default()
        };
        app.apply_chrome_settings_snapshot(&crate::settings_pane::ChromeSettings::from(&settings));
        let route = route_for_enabled_engines(&policy, &request, &app.engine_enablement);
        assert_eq!(route.engine_id, ENGINE_GENET_LIVERY);
        assert!(app.engine_enablement.is_enabled(ENGINE_GRAPHSHELL_INTERNAL));

        let option = crate::inspector_controls::viewer_options(&app, None)
            .into_iter()
            .find(|option| option.viewer.as_deref() == Some(ENGINE_GENET_READER))
            .expect("the globally disabled reader remains in the viewer inventory");
        assert!(option.disabled_in_settings);
        assert!(!option.selectable);
    }
}
