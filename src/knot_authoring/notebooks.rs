//! Explicit resident notebooks coexist with a hosted directory. Each
//! projection and every clip handle stay on the exact admitted route.
use super::*;
use domain_store::choices::Location;
use ostiary::app_admission::{AppId, AppRouteId};

fn route(here: Location) -> String {
    if here.is_personal() {
        "knot".into()
    } else {
        format!("knot/{}/{}", here.persona.as_uuid(), here.home.0)
    }
}

fn provider(address: &str) -> Result<Option<String>, String> {
    let Some(tail) = address.strip_prefix("knot://vault/") else {
        return Ok(None);
    };
    let bad = "Invalid notebook address";
    let parts = tail.split('/').collect::<Vec<_>>();
    let valid =
        |s: &str| uuid::Uuid::parse_str(s).is_ok_and(|id| !id.is_nil() && id.to_string() == s);
    let item = |id: &str| {
        !id.is_empty()
            && id != "."
            && id != ".."
            && !id.contains(['?', '#', '\\'])
            && !id.chars().any(char::is_control)
    };
    match &parts[..] {
        [id] if item(id) => Ok(Some("knot".into())),
        [persona, home, id] if valid(persona) && valid(home) && item(id) => {
            Ok(Some(format!("knot/{persona}/{home}")))
        },
        _ => Err(bad.into()),
    }
}

pub(super) fn connect(route: &str) -> Result<RetainedEndpointSession, String> {
    let route =
        AppRouteId::new(route).map_err(|error| format!("invalid resident Knot route: {error}"))?;
    let carrier = graphshell_door::projection::AppRouteCarrier::open_declared(
        AppId::new(crate::identity::CUSTODY_APP),
        route,
        crate::identity::app_declaration(),
    )
    .map_err(|error| format!("Could not open this notebook provider: {error}"))?;
    let profile = CapabilityProfile::new([
        PresentationCapability::EditableText,
        PresentationCapability::PortableCard,
    ]);
    RetainedEndpointSession::over(Box::new(carrier), profile).map_err(|e| e.to_string())
}

pub(crate) fn list_notebook(here: Location) -> Result<BTreeMap<String, String>, String> {
    let selected = route(here);
    let mut retained = connect(&selected)?;
    let session = retained.mount(0)?;
    let mut notes = BTreeMap::new();
    for (_, presentation) in retained.resolve_all(&session)? {
        if let ResolvedContent::EditableText(editable) = presentation.content {
            if provider(&editable.address)?.as_ref() != Some(&selected) {
                return Err("The notebook provider returned a different Mere".into());
            }
            let label = presentation.semantics.label;
            if notes.insert(editable.address, label).is_some() {
                return Err("Two notes share the same address in this notebook".into());
            }
        }
    }
    Ok(notes)
}

impl KnotAuthoringEngine {
    pub(super) fn hub_for(&self, address: &str) -> Result<Arc<KnotHub>, String> {
        let local = self
            .hub
            .clone()
            .ok_or_else(|| Self::no_local_vault(address))?;
        let Some(route) = provider(address)? else {
            return Ok(local);
        };
        // A configured vault or isolated endpoint already owns its legacy
        // addresses. An additional home never falls through to that hub.
        if route == "knot" && local.directory.is_none() {
            return Ok(local);
        }
        let mut visits = self
            .visits
            .lock()
            .map_err(|_| "The notebook registry is unavailable")?;
        if let Some(hub) = visits
            .notebooks
            .get(&route)
            .and_then(std::sync::Weak::upgrade)
        {
            return Ok(hub);
        }
        let hub = KnotHub::notebook(route.clone(), local.review_wake.clone());
        visits.notebooks.retain(|_, old| old.strong_count() > 0);
        visits.notebooks.insert(route, Arc::downgrade(&hub));
        Ok(hub)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_clip_keeps_its_provider_when_another_notebook_contains_the_same_id() {
        let p = uuid::Uuid::new_v4();
        let a = uuid::Uuid::new_v4();
        let b = uuid::Uuid::new_v4();
        let original = format!("knot://vault/{p}/{a}/field");
        let mut app = KnotAuthoringEngine {
            hub: Some(KnotHub::resident(Arc::new(|| {})).unwrap()),
            visits: Default::default(),
            publish_source: None,
            clip_target: Some(original.clone()),
            auto_resolve: false,
            auto_run: false,
        };
        let pinned = app.clip_handle().unwrap();
        for address in [
            format!("knot://vault/{p}/{b}/field"),
            format!("knot://vault/{}/{a}/field", uuid::Uuid::new_v4()),
            "knot://vault/field".into(),
        ] {
            app.clip_target = Some(address);
            let adjacent = app.clip_handle().unwrap();
            assert!(!pinned.same_admission(&adjacent));
            assert!(!Arc::ptr_eq(&pinned.hub, &adjacent.hub));
        }
        app.clip_target = Some(format!("knot://vault/{p}/field"));
        assert!(app.clip_handle().is_none());
        app.clip_target = Some(original);
        assert!(pinned.same_admission(&app.clip_handle().unwrap()));
    }

    #[test]
    fn provider_routes_keep_the_persona_home_and_legacy_namespace_distinct() {
        let p = uuid::Uuid::new_v4();
        let h = uuid::Uuid::new_v4();
        let key = format!("knot://vault/{p}/{h}/field");
        assert_eq!(provider(&key).unwrap(), Some(format!("knot/{p}/{h}")));
        assert_eq!(provider("knot://vault/field").unwrap(), Some("knot".into()));
        assert_eq!(provider("file:///local/field.djot").unwrap(), None);
        assert!(provider(&format!("knot://vault/{p}/field")).is_err());
        assert!(provider(&format!("knot://vault/{p}/{h}/..")).is_err());
        assert!(provider(&format!("knot://vault/{p}/{h}/field/extra")).is_err());
        assert!(provider(&format!("knot://vault/{p}/{}/field", uuid::Uuid::nil())).is_err());
    }
}
