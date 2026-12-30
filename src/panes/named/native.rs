use super::{Command, Controls, Editor, Outcome, Workbench, WorkspaceRecord, history};
use crate::{
    action::Effect,
    app::App,
    panes::{GraphId, PaneContent, SessionId, workspace_store},
    surface::FocusTarget,
};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct Personal {
    saved: Option<Value>,
    editor: Editor,
    error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    session: SessionId,
    workspace: String,
    graph: GraphId,
    data: Value,
}

fn path(root: &Path, workspace: &str, graph: GraphId) -> PathBuf {
    root.join("arrangements")
        .join(graph.as_uuid().to_string())
        .join(format!("{}.json", blake3::hash(workspace.as_bytes())))
}

fn read(target: &Path) -> Result<Option<Value>, String> {
    match std::fs::read(target) {
        Ok(bytes) => {
            let data = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            super::decode(&data)?;
            Ok(Some(data))
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

impl Personal {
    pub(crate) fn load(root: &Path, workspace: &str, graph: GraphId) -> Self {
        match read(&path(root, workspace, graph)) {
            Ok(saved) => Self {
                saved,
                ..Default::default()
            },
            Err(error) => Self {
                error: Some(format!("Could not load arrangements: {error}")),
                ..Default::default()
            },
        }
    }

    pub(crate) fn controls(&self, app: &super::Application) -> Controls {
        if let Some(error) = &self.error {
            return Controls {
                broken: true,
                notice: Some(error.clone()),
                ..Default::default()
            };
        }
        self.editor.controls(self.saved.as_ref(), app)
    }

    fn save(&mut self, target: &Path, data: Value) -> Result<(), String> {
        if read(target)? != self.saved {
            return Err("Saved arrangements changed outside this session".into());
        }
        workspace_store::write_record(target, &data).map_err(|e| e.to_string())?;
        self.saved = Some(data);
        Ok(())
    }
}

fn replace_layout(
    current: &mut Workbench,
    saved: Workbench,
    limits: platen::FormeLimits,
) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Bindings {
        #[serde(default)]
        view_documents: std::collections::BTreeMap<uuid::Uuid, uuid::Uuid>,
    }

    let local = current.to_persisted_json().map_err(|e| e.to_string())?;
    let mut bindings = serde_json::from_str::<Bindings>(&local)
        .map_err(|e| e.to_string())?
        .view_documents;
    for view in saved.open_members() {
        let document = saved.document_for_view(view);
        if view != document {
            bindings.insert(view, document);
        }
    }
    let (arrangement, geometry) = saved.to_arrangement();
    let restored =
        Workbench::from_arrangement_with_views(&arrangement, geometry.as_ref(), bindings);
    current.try_edit(limits, |layout| *layout = restored)
}

type Focus = std::collections::BTreeMap<crate::panes::PaneId, uuid::Uuid>;

impl super::Workspace<'_> {
    // Arrange or a follower often owns keyboard focus during Open. Record
    // the document being read, not an incidental selection in the map.
    fn bookmark(&self, app: &App, focus: &Focus) -> crate::scope_navigation::Visit {
        use crate::scope_navigation::{ScopeBookmark, ScopeLevel};
        let mut visit = app.scope_visit();
        if self.frame.reading_active()
            && let Some(pane) = self
                .frame
                .publisher()
                .filter(|_| self.frame.reading_source())
                .or_else(|| {
                    self.frame
                        .layout
                        .pane_for_kind(crate::panes::kind::WORKBENCH)
                })
            && let Some(view) = self
                .reading
                .slot_views()
                .filter_map(|slot| slot.members.get(slot.active).copied())
                .find(|view| focus.get(&pane) == Some(view))
                .or_else(|| {
                    self.reading
                        .slot_views()
                        .find_map(|slot| slot.members.get(slot.active).copied())
                })
        {
            let member = self.reading.document_for_view(view);
            let current = self
                .live_documents
                .as_ref()
                .and_then(|docs| docs.get(&view))
                .copied()
                .unwrap_or(member);
            let target = crate::reading_view::ReadTarget {
                pane,
                member,
                view: (view != member).then_some(view),
                detached: false,
            };
            if visit.place.level != ScopeLevel::Document || visit.place.focus != Some(current) {
                visit.place = visit.place.reading(self.graph, current);
            }
            visit.anchor = Some(ScopeBookmark {
                reader: Some(pane),
                view: Some(view),
                map: self.frame.layout.pane_for_kind(crate::panes::kind::GRAPH),
                reading: app.reading.anchors.get(&target).cloned(),
            });
        } else if visit.place.level == ScopeLevel::Document {
            visit.place = visit.place.project(ScopeLevel::Graph, None, None);
            visit.anchor = None;
        }
        visit
    }
}

enum Request {
    Edit(Command),
    Traverse(bool, usize),
}

impl App {
    pub(crate) fn write_arrangement(&mut self, write: Write) {
        if write.session != self.session_id
            || write.workspace != self.project.workspace_key()
            || write.graph != self.graph_runtimes.active_graph()
        {
            return;
        }
        let target = path(&self.session_dir(), &write.workspace, write.graph);
        let saved = &mut self.reading.named;
        let result = saved.save(&target, write.data);
        saved.editor.finish_save(result);
    }

    pub(crate) fn named_arrangement(&mut self, command: Command) -> Vec<Effect> {
        self.arrangement_request(Request::Edit(command))
    }

    pub(crate) fn traverse_arrangement(&mut self, forward: bool) -> Vec<Effect> {
        self.arrangement_request(Request::Traverse(forward, 1))
    }

    pub(crate) fn prior_arrangement(&mut self, distance: usize) -> Vec<Effect> {
        self.arrangement_request(Request::Traverse(false, distance))
    }

    fn arrangement_request(&mut self, request: Request) -> Vec<Effect> {
        match self.change_arrangement(request) {
            Ok(effects) => effects,
            Err(message) => {
                self.reading.named.editor.notice(message);
                vec![Effect::Redraw]
            },
        }
    }

    fn change_arrangement(&mut self, request: Request) -> Result<Vec<Effect>, String> {
        if matches!(request, Request::Edit(_))
            && let Some(reason) = &self.reading.named.error
        {
            return Err(reason.clone());
        }
        if let Some(reason) = &self.reading.workbench_error {
            return Err(reason.clone());
        }
        let mut outer = self.frisket.clone();
        if let Some(blueprint) = &self.primary_blueprint {
            let imported = crate::panes::workspace_blueprint::import(
                blueprint,
                outer.outer_workspace()?.as_ref(),
            )?;
            outer.root = crate::panes::PaneNode::Workspace(Box::new(imported));
        }
        let graph = self.graph_runtimes.active_graph();
        let forme = incipit::forme::FormeRef::Identity(*graph.as_uuid());
        let frame = WorkspaceRecord::capture(outer, self.active_pane, Some(self.next_pane_id))?
            .with_publisher(self.primary_publisher());
        let present = self
            .graph_runtimes
            .graph()
            .nodes()
            .map(|(_, n)| n.id)
            .collect();
        let empty = Workbench::new();
        let layout = self
            .forme_runtimes
            .get(graph, forme)
            .map_or(&empty, |runtime| &runtime.workbench);
        let mut documents = std::collections::BTreeMap::new();
        if let Some(pane) = frame.layout.pane_for_kind(crate::panes::kind::WORKBENCH) {
            for view in layout.open_members() {
                if self.reading.pages.contains(view) {
                    documents.insert(view, self.live_document(self.read_target(pane, view)));
                }
            }
        }
        let mut focus: Focus = frame
            .layout
            .iter_leaves()
            .filter(|(_, content, _)| matches!(content, PaneContent::Workbench))
            .filter_map(|(pane, _, _)| self.active_tile(pane).map(|view| (pane, view)))
            .collect();
        let workspace = super::Workspace {
            app: &self.project,
            graph,
            frame: &frame,
            reading: layout,
            present: &present,
            live_documents: Some(documents),
        };
        let scope = &self.reading.scope;
        let mut step = None;
        let mut name = None;
        let outcome = match request {
            Request::Edit(command) => {
                if let Command::Open(label) = &command {
                    name = Some(label.clone());
                }
                let named = &mut self.reading.named;
                named
                    .editor
                    .command(command, named.saved.as_ref(), workspace.clone())?
            },
            Request::Traverse(forward, distance) => {
                let (navigation, value) = history::menu::destination(
                    scope.navigation.clone(),
                    &scope.crossings,
                    forward,
                    distance,
                )?;
                let (restored, previous) = workspace.traverse(value, forward)?;
                focus = previous;
                step = Some(navigation);
                Outcome::Open(Box::new(restored))
            },
        };
        match outcome {
            Outcome::Changed => Ok(vec![Effect::Redraw]),
            Outcome::Save(data) => Ok(vec![
                Effect::SaveArrangement(Box::new(Write {
                    session: self.session_id,
                    workspace: self.project.workspace_key(),
                    graph,
                    data,
                })),
                Effect::Redraw,
            ]),
            Outcome::Open(layout) => {
                if scope.pending.is_some()
                    || workspace
                        .reading
                        .open_members()
                        .into_iter()
                        .any(|view| self.content.surface_traversal_pending(view))
                {
                    return Err("Wait for navigation to finish".into());
                }
                let (navigation, edge) = if let Some(navigation) = step {
                    (navigation, None)
                } else {
                    let edge = workspace.crossing(
                        name.ok_or("Missing arrangement name")?,
                        &layout,
                        &focus,
                    )?;
                    let origin = workspace.bookmark(self, &focus);
                    let destination = workspace.replaced(&layout).bookmark(self, &focus);
                    let (nav, index) =
                        history::append(scope.navigation.clone(), origin, destination)?;
                    (nav, Some((index, edge)))
                };
                let super::Restored {
                    frame,
                    reading,
                    live_documents,
                } = *layout;
                let mut live = Vec::new();
                for view in reading.open_members() {
                    if self.reading.pages.contains(view) || live_documents.contains_key(&view) {
                        let origin = reading.document_for_view(view);
                        live.push((
                            view,
                            origin,
                            live_documents.get(&view).copied().unwrap_or(origin),
                        ));
                    }
                }
                self.open_arrangement(graph, frame, reading, &focus)?;
                let mut effects = Vec::new();
                for (view, origin, current) in live {
                    effects.extend(self.restore_live_document(view, origin, current));
                }
                if let Some((index, value)) = edge {
                    self.reading.scope.crossings.insert(index, value);
                }
                self.reading.scope.reader =
                    navigation.current().and_then(|v| v.anchor.as_ref()?.reader);
                self.reading.scope.navigation = navigation;
                self.reading.scope.hint = None;
                effects.extend(self.arrangement_anchors());
                effects.extend([
                    Effect::SaveSession,
                    Effect::SaveReadingPreferences,
                    Effect::Redraw,
                ]);
                Ok(effects)
            },
        }
    }

    pub(crate) fn arrangement_anchors(&self) -> Vec<Effect> {
        let mut effects = Vec::new();
        for (pane, content, _) in self.frisket.iter_leaves() {
            if matches!(content, PaneContent::Workbench)
                && let Some(layout) = self.workbench_for_pane(pane)
            {
                for slot in layout.slot_views() {
                    if let Some(&view) = slot.members.get(slot.active) {
                        let target = self.read_target(pane, view);
                        if let Some(anchor) = self.reading.anchors.get(&target) {
                            effects.push(Effect::RestoreReadingAnchor {
                                target,
                                anchor: anchor.clone(),
                            });
                        }
                    }
                }
            }
        }
        effects
    }

    fn open_arrangement(
        &mut self,
        graph: GraphId,
        frame: WorkspaceRecord,
        workbench: Workbench,
        focus: &Focus,
    ) -> Result<(), String> {
        let panes = frame
            .layout
            .iter_leaves()
            .map(|(id, _, _)| id)
            .collect::<std::collections::HashSet<_>>();
        if let Some((pane, _, _)) = self
            .lenses
            .iter()
            .flatten()
            .flat_map(|l| l.iter_leaves())
            .find(|(id, _, _)| panes.contains(id))
        {
            return Err(format!("Pane {} is in another window", pane.0));
        }
        let current = frame.current;
        let publisher = frame.publisher();
        let next = frame.next_identity();
        let forme = incipit::forme::FormeRef::Identity(*graph.as_uuid());
        let views = workbench.open_members();
        let active: Vec<_> = workbench
            .slot_views()
            .filter_map(|slot| slot.members.get(slot.active).copied())
            .collect();
        let runtime = self.forme_runtimes.get_or_create(graph, forme);
        replace_layout(
            &mut runtime.workbench,
            workbench,
            self.project.forme_limits(),
        )?;
        self.next_pane_id = self.next_pane_id.max(next);
        self.frisket = frame.layout;
        self.primary_blueprint = None;
        self.maximized = None;
        self.index_pane_spaces();
        self.reading.active.retain(|pane, _| {
            panes.contains(pane)
                || self
                    .lenses
                    .iter()
                    .flatten()
                    .any(|layout| layout.iter_leaves().any(|(id, _, _)| id == *pane))
        });
        let leaves: Vec<_> = self
            .frisket
            .iter_leaves()
            .map(|(id, content, _)| (id, content.clone()))
            .collect();
        for (pane, content) in leaves {
            match content {
                PaneContent::Orrery => {
                    self.graph_views.bind_graph(pane, graph);
                    self.publish_graph_context(pane);
                },
                PaneContent::Workbench => {
                    let view = focus
                        .get(&pane)
                        .copied()
                        .filter(|id| active.contains(id))
                        .or_else(|| active.first().copied());
                    // Seed each new showing independently, including the
                    // ones that will only receive focus later. Otherwise a
                    // first click on C inherits B's lineage.
                    for &id in &views {
                        let target = self.read_target(pane, id);
                        self.reading.trails.entry(target).or_insert_with(|| {
                            let mut trail = tabard::ReadingTrail::default();
                            trail.visit(crate::reading_view::ReadVisit {
                                graph,
                                member: target.member,
                                view: target.view,
                            });
                            trail
                        });
                    }
                    if let Some(view) = view {
                        self.remember_reading(self.read_target(pane, view));
                    } else {
                        self.reading.active.remove(&pane);
                        self.publish_member_context(pane, None);
                    }
                },
                _ => {},
            }
        }
        self.active_pane = Some(current);
        self.restore_publisher(publisher);
        self.focus = match self.pane_content(current) {
            Some(PaneContent::Orrery) => FocusTarget::Graph(current),
            _ => FocusTarget::Pane(current),
        };
        Ok(())
    }
}
