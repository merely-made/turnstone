use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use uuid::Uuid;

use pandect::{AcceptAll, FacetId, NodeFacetStore};

use super::browser_node_state::{BrowserNodeState, BrowserNodeStates};

pub const WEB_SCROLL: &str = "web.scroll";
pub const WEB_FORM_DRAFT: &str = "web.form_draft";
pub const WEB_VIEWER: &str = "web.viewer";
pub const WEB_COMPAT: &str = "web.compat";
pub const WEB_CONTENT: &str = "web.content";
pub const WEB_PAGE_SCALE: &str = "web.page_scale";

pub const WEB_ORIGIN_VIEWER: &str = "web.origin_viewer";

pub(crate) fn web_origin(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

fn origin_id(origin: &str) -> Uuid {
    let key = blake3::derive_key("Turnstone web origin node v1", origin.as_bytes());
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&key[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

const WEB_FACETS: [&str; 7] = [
    WEB_ORIGIN_VIEWER,
    WEB_SCROLL,
    WEB_FORM_DRAFT,
    WEB_VIEWER,
    WEB_COMPAT,
    WEB_CONTENT,
    WEB_PAGE_SCALE,
];

pub fn write_web_states(store: &mut NodeFacetStore, states: &BrowserNodeStates) {
    write_web_states_since(store, states, None);
}

pub fn write_web_states_since(
    store: &mut NodeFacetStore,
    states: &BrowserNodeStates,
    written: Option<(&NodeFacetStore, &BrowserNodeStates)>,
) {
    let facets = WEB_FACETS.map(FacetId::new);
    let origins: BTreeMap<Uuid, (&String, &String)> = states
        .origin_viewers
        .iter()
        .map(|(origin, viewer)| (origin_id(origin), (origin, viewer)))
        .collect();
    let mut due: BTreeSet<Uuid> = origins.keys().copied().collect();
    if let Some((facets_then, states_then)) = written {
        due.extend(store.unshared_nodes(facets_then));
        due.extend(states_then.origin_viewers.keys().map(|origin| origin_id(origin)));
        due.extend(states_then.nodes.keys().filter(|id| !states.nodes.contains_key(*id)));
        due.extend(
            states
                .nodes
                .iter()
                .filter(|(id, state)| states_then.nodes.get(*id) != Some(*state))
                .map(|(id, _)| id),
        );
    } else {
        due.extend(
            store
                .iter()
                .filter(|(_, held)| facets.iter().any(|facet| held.has(facet)))
                .map(|(id, _)| id),
        );
        due.extend(states.nodes.keys());
    }
    for id in due {
        let state = states.nodes.get(&id);
        for facet in &facets {
            let value = if facet.as_str() == WEB_ORIGIN_VIEWER {
                origins
                    .get(&id)
                    .map(|(origin, viewer)| json!({"origin": origin, "viewer": viewer}))
            } else {
                state.and_then(|state| web_value(state, facet.as_str()))
            };
            if store.get(&id, facet) == value.as_ref() {
                continue;
            }
            match value {
                Some(value) => drop(store.set(id, facet.clone(), value, &AcceptAll)),
                None => drop(store.remove(&id, facet)),
            }
        }
    }
}

fn web_value(state: &BrowserNodeState, facet: &str) -> Option<Value> {
    match facet {
        WEB_SCROLL => state.scroll.map(|(x, y)| json!({ "x": x, "y": y })),
        WEB_FORM_DRAFT => state.form_draft.as_ref().map(|draft| json!(draft)),
        WEB_VIEWER => state.viewer_override.as_ref().map(|viewer| json!(viewer)),
        WEB_COMPAT => state.compat_mode.then(|| json!(true)),
        WEB_CONTENT => state.content_on.then(|| json!(true)),
        WEB_PAGE_SCALE => state.page_scale.map(|scale| json!(scale)),
        _ => None,
    }
}

pub fn read_web_states(store: &NodeFacetStore) -> BrowserNodeStates {
    let mut states = BrowserNodeStates::new();
    let scroll = FacetId::new(WEB_SCROLL);
    let draft = FacetId::new(WEB_FORM_DRAFT);
    let viewer = FacetId::new(WEB_VIEWER);
    let compat = FacetId::new(WEB_COMPAT);
    let content = FacetId::new(WEB_CONTENT);
    let scale = FacetId::new(WEB_PAGE_SCALE);
    let origin_viewer = FacetId::new(WEB_ORIGIN_VIEWER);
    for (id, facets) in store.iter() {
        if let Some(value) = facets.get(&origin_viewer)
            && let Some(origin) = value.get("origin").and_then(Value::as_str)
            && web_origin(origin).as_deref() == Some(origin)
            && *id == origin_id(origin)
            && let Some(engine) = value.get("viewer").and_then(Value::as_str)
            && !engine.is_empty()
        {
            states.origin_viewers.insert(origin.into(), engine.into());
        }
        let state = BrowserNodeState {
            scroll: facets.get(&scroll).and_then(|v| {
                let x = v.get("x")?.as_f64()? as f32;
                let y = v.get("y")?.as_f64()? as f32;
                (x.is_finite() && y.is_finite()).then_some((x, y))
            }),
            form_draft: facets
                .get(&draft)
                .and_then(Value::as_str)
                .map(str::to_string),
            viewer_override: facets
                .get(&viewer)
                .and_then(Value::as_str)
                .map(str::to_string),
            compat_mode: facets
                .get(&compat)
                .and_then(Value::as_bool)
                .unwrap_or(false),
            content_on: facets
                .get(&content)
                .and_then(Value::as_bool)
                .unwrap_or(false),
            page_scale: facets.get(&scale).and_then(|v| {
                let s = v.as_f64()? as f32;
                s.is_finite().then_some(s)
            }),
        };
        if !state.is_empty() {
            states.nodes.insert(*id, state);
        }
    }
    states
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BrowserNodeStates {
        let mut states = BrowserNodeStates::new();
        let a = states.entry(Uuid::from_u128(0xa));
        a.scroll = Some((0.0, 420.5));
        a.viewer_override = Some("reader".to_string());
        a.content_on = true;
        a.page_scale = Some(1.25);
        let b = states.entry(Uuid::from_u128(0xb));
        b.compat_mode = true;
        b.form_draft = Some("dear sir".to_string());
        states
    }

    #[test]
    fn write_then_read_round_trips() {
        let mut store = NodeFacetStore::new();
        let original = sample();
        write_web_states(&mut store, &original);
        assert_eq!(read_web_states(&store), original);
    }

    #[test]
    fn default_fields_write_no_facet() {
        let mut store = NodeFacetStore::new();
        write_web_states(&mut store, &sample());
        let a = Uuid::from_u128(0xa);
        assert!(store.get(&a, &FacetId::new(WEB_COMPAT)).is_none());
        assert!(store.get(&a, &FacetId::new(WEB_FORM_DRAFT)).is_none());
        assert!(store.get(&a, &FacetId::new(WEB_CONTENT)).is_some());
        assert!(store.get(&a, &FacetId::new(WEB_PAGE_SCALE)).is_some());
    }

    #[test]
    fn a_rewrite_clears_stale_web_state_but_not_other_namespaces() {
        let mut store = NodeFacetStore::new();
        let a = Uuid::from_u128(0xa);
        write_web_states(&mut store, &sample());
        store
            .set(a, FacetId::new("arrangement.pin"), json!(true), &AcceptAll)
            .unwrap();
        write_web_states(&mut store, &BrowserNodeStates::new());
        assert!(read_web_states(&store).nodes.is_empty());
        assert_eq!(
            store.get(&a, &FacetId::new("arrangement.pin")),
            Some(&json!(true)),
            "the web rewrite must not disturb other namespaces"
        );
    }

    #[test]
    fn a_later_write_leaves_pages_whose_state_stayed_alone() {
        let mut store = NodeFacetStore::new();
        let mut states = sample();
        write_web_states(&mut store, &states);
        let (kept, before) = (store.clone(), states.clone());
        write_web_states_since(&mut store, &states, Some((&kept, &before)));
        assert!(store.unshared_nodes(&kept).is_empty());

        let (a, b, c) = (Uuid::from_u128(0xa), Uuid::from_u128(0xb), Uuid::from_u128(0xc));
        states.remove(b);
        states.entry(c).content_on = true;
        write_web_states_since(&mut store, &states, Some((&kept, &before)));
        assert_eq!(read_web_states(&store), states);
        assert_eq!(store.unshared_nodes(&kept), [&b, &c]);

        store.remove(&a, &FacetId::new(WEB_SCROLL));
        write_web_states_since(&mut store, &states, Some((&kept, &before)));
        assert_eq!(read_web_states(&store), states);
    }

    #[test]
    fn a_malformed_field_defaults_without_losing_the_rest() {
        let mut store = NodeFacetStore::new();
        let a = Uuid::from_u128(0xa);
        store
            .set(a, FacetId::new(WEB_SCROLL), json!("nope"), &AcceptAll)
            .unwrap();
        store
            .set(a, FacetId::new(WEB_PAGE_SCALE), json!("nope"), &AcceptAll)
            .unwrap();
        store
            .set(a, FacetId::new(WEB_CONTENT), json!(true), &AcceptAll)
            .unwrap();
        let states = read_web_states(&store);
        let state = states.get(a).expect("the node still reads");
        assert!(state.scroll.is_none(), "garbage scroll defaults");
        assert!(state.page_scale.is_none(), "garbage page_scale defaults");
        assert!(state.content_on, "the good field survives");
    }
}
