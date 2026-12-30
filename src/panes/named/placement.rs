use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Placement {
    // An absent choice is a pre-D125 snapshot. Leave unrelated entries
    // byte-for-value intact when updating a different named layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) opens_on: Option<Opening>,
    pub(super) panes: Value,
    reading: Value,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    live_documents: BTreeMap<Uuid, Uuid>,
}

pub struct Restored {
    pub frame: WorkspaceRecord,
    pub reading: Workbench,
    pub live_documents: BTreeMap<Uuid, Uuid>,
}

#[derive(Clone)]
pub struct Workspace<'a> {
    pub app: &'a Application,
    pub graph: GraphId,
    pub frame: &'a WorkspaceRecord,
    pub reading: &'a Workbench,
    pub present: &'a HashSet<Uuid>,
    pub live_documents: Option<BTreeMap<Uuid, Uuid>>,
}

impl Workspace<'_> {
    pub(super) fn capture(&self) -> Result<Placement, String> {
        let mut frame = self.frame.clone();
        let outer = frame.layout.workspace_mut().ok_or("Invalid workspace")?;
        outer.view_states.clear();
        outer.descriptors.clear();
        let (arrangement, geometry) = self.reading.to_arrangement();
        let bindings = self
            .reading
            .open_members()
            .into_iter()
            .filter_map(|id| {
                let document = self.reading.document_for_view(id);
                (document != id).then_some((id, document))
            })
            .collect();
        let visible =
            Workbench::from_arrangement_with_views(&arrangement, geometry.as_ref(), bindings);
        visible.validate_limits(self.app.forme_limits())?;
        let json = visible.to_persisted_json().map_err(|e| e.to_string())?;
        let live_documents = self
            .live_documents
            .iter()
            .flat_map(|current| current.iter())
            .filter(|(view, member)| {
                visible.has_tile(**view) && visible.document_for_view(**view) != **member
            })
            .map(|(&view, &member)| (view, member))
            .collect();
        Ok(Placement {
            live_documents,
            opens_on: Some(Opening::Current),
            panes: serde_json::to_value(frame).map_err(|e| e.to_string())?,
            reading: serde_json::from_str(&json).map_err(|e| e.to_string())?,
        })
    }

    pub(super) fn open(&self, layout: &Placement) -> Result<Restored, String> {
        let mut frame = WorkspaceRecord::restore(layout.panes.clone(), self.graph)?;
        let mut missing = Vec::new();
        let local = self.frame.layout.outer_workspace()?;
        let outer = frame.layout.workspace_mut().ok_or("Invalid workspace")?;
        if !outer.view_states.is_empty() || !outer.descriptors.is_empty() {
            return Err("Named arrangements cannot supply private pane state".into());
        }
        // Borrow the Platen fields separately from the saved activity role.
        let outer = std::ops::DerefMut::deref_mut(outer);
        for (&id, pane) in &outer.panes {
            let kind = pane.0.kind_id();
            if !self.app.available(kind.as_str()) {
                missing.push(format!("pane {}", kind.as_str()));
            }
            if let super::super::PaneContent::Tile(document) = pane.0
                && !self.present.contains(&document)
            {
                missing.push(format!("document {document}"));
            }
            if let Some(current) = local.panes.get(&id) {
                if current != pane {
                    return Err(format!("Pane {id} has a different binding"));
                }
                if let Some(spec) = local.descriptors.get(&id) {
                    outer.descriptors.insert(id, spec.clone());
                }
                if let Some(state) = local.view_states.get(&id) {
                    outer.view_states.insert(id, state.clone());
                }
            }
        }
        frame.retain_cursor(self.frame);
        let arrangement: incipit::forme::Arrangement =
            serde_json::from_value(layout.reading["arrangement"].clone())
                .map_err(|e| format!("Invalid reading layout: {e}"))?;
        for member in arrangement.referenced_members() {
            if !self.present.contains(&member) {
                missing.push(format!("document {member}"));
            }
        }
        for member in layout.live_documents.values() {
            if self.live_documents.is_none() || !self.present.contains(member) {
                missing.push(format!("live document {member}"));
            }
        }
        if !missing.is_empty() {
            return Err(format!("Unavailable: {}", missing.join(", ")));
        }
        let limits = self.app.forme_limits();
        let reading = Workbench::from_persisted_json_with_limits(
            &layout.reading.to_string(),
            self.present,
            limits,
        )?;
        for view in reading.open_members() {
            let current = self.reading.document_for_view(view);
            if (self.reading.has_tile(view) || current != view)
                && current != reading.document_for_view(view)
            {
                return Err(format!("Reading view {view} has a different document"));
            }
        }
        if layout
            .live_documents
            .keys()
            .any(|id| !reading.has_tile(*id))
        {
            return Err("Live document is not part of this arrangement".into());
        }
        Ok(Restored {
            frame,
            reading,
            live_documents: layout.live_documents.clone(),
        })
    }
}
