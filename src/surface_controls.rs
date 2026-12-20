use periplus::{AcceptAll, FacetId};
use cartography::canvas::Canvas;
use kernel::graph::{Graph, NodeFacetStore};
use kernel::persistence::GraphSnapshot;
use serde_json::Value;
use uuid::Uuid;
const RECYCLE_LABELS: &str = "turnstone.controls.v1.unqualified-recycle-labels";
#[derive(Clone, Copy, Debug)]
pub(crate) enum Control {
    Keep,
    Feed,
    FeedEntry,
    Unread,
}
impl Control {
    fn facet(self) -> &'static str {
        match self {
            Self::Keep => "turnstone.controls.v1.keep",
            Self::Feed => "turnstone.controls.v1.feed",
            Self::FeedEntry => "turnstone.controls.v1.feed-entry",
            Self::Unread => "turnstone.controls.v1.unread",
        }
    }
}
pub(crate) fn is_legacy_label(label: &str) -> bool {
    use crate::feed::{FEED_ENTRY_TAG, FEED_TAG, KEEP_TAG, UNREAD_TAG};
    matches!(label, KEEP_TAG | FEED_TAG | FEED_ENTRY_TAG | UNREAD_TAG)
}
pub(crate) fn read(graph: &Graph, member: Uuid, control: Control) -> bool {
    graph.get_node_by_id(member).is_some()
        && graph
            .facets()
            .get(&member, &FacetId::new(control.facet()))
            .and_then(Value::as_bool)
            .unwrap_or(false)
}
pub(crate) fn set(canvas: &mut Canvas, member: Uuid, control: Control, enabled: bool) -> bool {
    if canvas.graph().get_node_by_id(member).is_none() {
        return false;
    }
    crate::graph_facets::edit_canvas_facets(canvas, |facets| {
        set_facets(facets, member, control, enabled)
    })
    .unwrap_or_else(|error| {
        tracing::warn!(%member, %error, "Surface control facet edit was refused");
        false
    })
}
pub(crate) fn set_facets(
    facets: &mut NodeFacetStore,
    member: Uuid,
    control: Control,
    enabled: bool,
) -> bool {
    let id = FacetId::new(control.facet());
    if let Some(value) = facets.get(&member, &id) {
        let Some(old) = value.as_bool() else {
            tracing::warn!(%member,facet=control.facet(),"invalid Surface control retained");
            return false;
        };
        if old == enabled {
            return false;
        }
    }
    facets
        .set(member, id, Value::Bool(enabled), &AcceptAll)
        .is_ok()
}
pub(crate) fn has_legacy_labels(snapshot: &GraphSnapshot) -> bool {
    snapshot
        .nodes
        .iter()
        .flat_map(|node| &node.tags)
        .any(|label| is_legacy_label(label))
}
pub(crate) fn preserve_recycle_labels(canvas: &mut Canvas, member: Uuid, tags: &[String]) {
    let labels: Vec<&str> = tags
        .iter()
        .filter(|label| is_legacy_label(label))
        .map(String::as_str)
        .collect();
    if !labels.is_empty()
        && canvas
            .facets()
            .get(&member, &FacetId::new(RECYCLE_LABELS))
            .is_none()
    {
        if let Err(error) = crate::graph_facets::edit_canvas_facets(canvas, |facets| {
            facets.set(
                member,
                FacetId::new(RECYCLE_LABELS),
                serde_json::json!(labels),
                &AcceptAll,
            )
        }) {
            tracing::warn!(%member, %error, "recycle label projection was refused");
        }
    }
}
