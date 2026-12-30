//! Layout crossings annotate the existing scope lineage. There is no second
//! cursor. The child visit identifies an edge even after Back and a fork.
use super::*;
use cambium::scope_navigation::{ScopeNavigation, ScopeValue, ScopeVisit};

pub mod menu;

pub type Crossings = BTreeMap<usize, Value>;

#[derive(Serialize, Deserialize)]
struct Crossing<F> {
    name: String,
    workspace: String,
    graph: GraphId,
    before: Placement,
    after: Placement,
    focus: F,
}

// Cambium exposes visits in append order, then remembered places. The
// references are only used to locate the actual slot: two visits with
// identical contents are still different stops. Only ordinals persist.
fn ordinal<P: ScopeValue, A: ScopeValue>(
    nav: &ScopeNavigation<P, A>,
    bookmark: &ScopeVisit<P, A>,
) -> Option<usize> {
    nav.visits().position(|visit| std::ptr::eq(visit, bookmark))
}

pub fn crossing<'a, P: ScopeValue, A: ScopeValue>(
    nav: &ScopeNavigation<P, A>,
    crossings: &'a Crossings,
    forward: bool,
) -> Option<&'a Value> {
    if crossings.is_empty() {
        return None;
    }
    let destination = nav.destination(forward)?;
    let child = if forward { destination } else { nav.current()? };
    crossings.get(&ordinal(nav, child)?)
}

/// Prepare a new edge on a candidate trail, before publishing either layout.
/// Open can change *only* the tiles. For that case temporarily distinguish
/// the departing bookmark so visit() doesn't coalesce equal places. Neither
/// the underlying Stemma entries nor remembered places need a new identity.
pub fn append<P: ScopeValue, A: ScopeValue>(
    mut saved: ScopeNavigation<P, A>,
    origin: ScopeVisit<P, A>,
    destination: ScopeVisit<P, A>,
) -> Result<(ScopeNavigation<P, A>, usize), String> {
    let same = origin.place == destination.place;
    saved.capture(origin);
    let next = if !same {
        saved.visit(destination);
        saved
    } else {
        let current = saved.current().ok_or("Missing arrangement origin")?;
        let mut marked = saved.try_map(|v| {
            Ok(ScopeVisit {
                place: (v.place.clone(), std::ptr::eq(v, current)),
                camera: v.camera,
                anchor: v.anchor.clone(),
            })
        })?;
        marked.visit(ScopeVisit {
            place: (destination.place, false),
            camera: destination.camera,
            anchor: destination.anchor,
        });
        marked.try_map(|v| {
            Ok(ScopeVisit {
                place: v.place.0.clone(),
                camera: v.camera,
                anchor: v.anchor.clone(),
            })
        })?
    };
    let index = next
        .current()
        .and_then(|v| ordinal(&next, v))
        .ok_or("Missing arrangement destination")?;
    Ok((next, index))
}

impl Workspace<'_> {
    /// Store the two placements, not a command to reopen a mutable catalog
    /// entry. Per-view trails, anchors and pane preferences remain personal.
    pub fn crossing<F: Serialize>(
        &self,
        name: String,
        opened: &Restored,
        focus: F,
    ) -> Result<Value, String> {
        let after = self.replaced(opened);
        serde_json::to_value(Crossing {
            name,
            workspace: self.app.workspace_key(),
            graph: self.graph,
            before: self.capture()?,
            after: after.capture()?,
            focus,
        })
        .map_err(|e| e.to_string())
    }

    pub(super) fn replaced<'a>(&'a self, opened: &'a Restored) -> Workspace<'a> {
        Workspace {
            frame: &opened.frame,
            reading: &opened.reading,
            live_documents: Some(opened.live_documents.clone()),
            ..self.clone()
        }
    }

    pub fn traverse<F: serde::de::DeserializeOwned>(
        &self,
        value: &Value,
        forward: bool,
    ) -> Result<(Restored, F), String> {
        let crossing: Crossing<F> =
            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        if crossing.workspace != self.app.workspace_key() || crossing.graph != self.graph {
            return Err("Arrangement history belongs to another workspace or graph".into());
        }
        let placement = if forward {
            crossing.after
        } else {
            crossing.before
        };
        let layout = self.open(&placement)?;
        Ok((layout, crossing.focus))
    }
}
