use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cambium::{DomHandle, GenetAppRunner, RetainedSurfaceSession, el};
use chirograph::PortableCardV1;
use mere_view::{MereView, MereViewModel, MereViewRequest, MereViewState, StatusNote, ViewStatus};
use sprigging::LeafRegistry;
use surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId, SurfaceSourceShape,
};

use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SerializedSource, SourceRef, SourceSchemaId};

use super::{Child, controls, worker};

pub(crate) use crate::application::kind::invited_graph::{LABEL, PANE_KIND, SOURCE_SCHEMA};
/// Where invitations opened from links are kept, inside the data folder.
pub(crate) const KEPT_FOLDER: &str = "invited";
const GRAPH_LEAF: u64 = 0x636f_6f70;
const CONTROL_HEIGHT: u32 = 232;
const DETAIL_HEIGHT: u32 = 104;
const CSS: &str = "
.graph-coop-guest-controls { box-sizing: border-box; height: 232px; flex-shrink: 0; overflow: auto; }
.graph-coop-guest-controls .coop-panel { display: flex; flex-wrap: wrap; column-gap: 8px; align-items: center; }
.graph-coop-guest-controls .coop-panel h2 { flex: 1; }
.graph-coop-guest-controls .coop-panel h2, .graph-coop-guest-controls #coop-reconnect { order: -1; }
.graph-coop-guest-controls .coop-panel p { flex-basis: 100%; }
.graph-coop-guest-controls .coop-panel label { flex: 1 1 calc(50% - 4px); min-width: 0; }
";

#[derive(Clone)]
pub(crate) struct Visit {
    pub(crate) invitation: PathBuf,
    pub(crate) contact: PathBuf,
}

impl Visit {
    pub(crate) fn kept_in(kept: &Path, graph: uuid::Uuid) -> Self {
        let folder = kept.join(graph.to_string());
        Self {
            invitation: folder.join("invitation.json"),
            contact: folder.join("contact.json"),
        }
    }
}

fn source_with(payload: serde_json::Value) -> PaneSource {
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload,
        },
    })
}

pub(crate) fn source() -> PaneSource {
    source_with(serde_json::json!({}))
}

#[cfg_attr(not(feature = "authoring"), allow(dead_code))]
pub(crate) fn kept_source(graph: uuid::Uuid) -> PaneSource {
    source_with(serde_json::json!({ "graph": graph }))
}

fn kept_graph(pane: &PaneSource) -> Option<uuid::Uuid> {
    let PaneSource::Fixed(SourceRef::External { payload, .. }) = pane else {
        return None;
    };
    let graph = payload.payload.get("graph")?.as_str()?.parse().ok()?;
    (*pane == kept_source(graph)).then_some(graph)
}

pub(crate) struct Provider {
    kind: PaneKindId,
    schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    stylesheet: String,
    wake: armillary::Wake,
    visit: Option<Visit>,
    data_root: PathBuf,
}

impl Provider {
    pub(crate) fn new(wake: armillary::Wake, data_root: PathBuf) -> Self {
        Self {
            kind: PaneKindId::new(PANE_KIND),
            schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SOURCE_SCHEMA),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
            stylesheet: format!(
                "{} {} {} {} {CSS}",
                cambium::GRAPH_CANVAS_SWATCH_CSS,
                mere_view::MERE_VIEW_CSS,
                crate::resident_graph::CSS,
                controls::CSS,
            ),
            wake,
            visit: None,
            data_root,
        }
    }

    pub(crate) fn with_visit(mut self, visit: Option<Visit>) -> Self {
        self.visit = visit;
        self
    }
}

impl SurfaceProvider for Provider {
    fn pane_kind(&self) -> &PaneKindId {
        &self.kind
    }

    fn source_schema(&self) -> Option<&SourceSchemaId> {
        Some(&self.schema)
    }

    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn stylesheet(&self) -> &str {
        &self.stylesheet
    }

    fn admit(
        &self,
        pane: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        let kept = kept_graph(pane);
        if kept.is_none() && pane != &source() {
            return Err(SurfaceAdmissionError::InvalidPayload {
                schema: self.schema.clone(),
                message: "This invited graph source is unsupported.".into(),
            });
        }

        let dirty = Arc::new(AtomicBool::new(false));
        let visit = kept
            .map(|graph| Visit::kept_in(&self.data_root.join(KEPT_FOLDER), graph))
            .or_else(|| self.visit.clone());
        let panel = visit.map(|visit| {
            let dirty = dirty.clone();
            let wake = self.wake.clone();
            worker::Panel::new(
                String::new(),
                Some((visit, self.data_root.clone())),
                Arc::new(move || {
                    dirty.store(true, Ordering::Release);
                    wake();
                }),
            )
        });
        let status = match &panel {
            Some(panel) => ViewStatus::Building(StatusNote {
                message: panel.update.status.clone(),
                action: None,
            }),
            None => ViewStatus::Empty(StatusNote {
                message: "Open your invitation and contact files to connect to this graph.".into(),
                action: None,
            }),
        };
        let state = State {
            panel,
            model: MereViewModel {
                title: LABEL.into(),
                status,
                ..Default::default()
            },
            view: MereViewState::default(),
            focused: None,
            cards: HashMap::new(),
            size: (1, 1),
            action_generation: uuid::Uuid::new_v4(),
        };
        Ok(Box::new(
            cambium::RunnerSurfaceSession::new(
                self.descriptor.clone(),
                GenetAppRunner::new(dom, view as fn(&State) -> Child<State>, state),
                |_| SurfaceAvailability::Available,
                |_, _| {},
                |()| Vec::new(),
            )
            .with_record(|state| {
                Some(crate::resident_graph::surface_record(
                    LABEL,
                    &state.model.title,
                    &state.model.status,
                    state.focused.as_deref(),
                    state.record(),
                ))
            })
            .with_actions(State::action_offers, State::submit_record_action)
            .with_leaf_painter(LeafRegistry::new(), |state, leaves| {
                let leaf = state
                    .mere_view()
                    .paint_leaf(crate::resident_graph::node_color);
                leaves.insert(GRAPH_LEAF, Box::new(leaf));
            })
            .with_refresh(move |runner, viewport| {
                let size = (
                    viewport.width.max(1.0) as u32,
                    (viewport.height as u32)
                        .saturating_sub(DETAIL_HEIGHT + CONTROL_HEIGHT)
                        .max(96),
                );
                let changed = dirty.swap(false, Ordering::AcqRel);
                if !changed && runner.state().size == size {
                    return false;
                }
                runner.update(|state| {
                    if changed {
                        state.refresh();
                    }
                    state.size = size;
                    state.view.lay_out(&state.model, size.0, size.1);
                });

                true
            }),
        ))
    }
}

struct State {
    panel: Option<worker::Panel>,
    model: MereViewModel,
    view: MereViewState,
    focused: Option<String>,
    cards: HashMap<String, PortableCardV1>,
    size: (u32, u32),
    action_generation: uuid::Uuid,
}

fn rename_title(values: &[(String, String)], max_bytes: usize) -> Result<String, String> {
    let [(name, title)] = values else {
        return Err("Enter a title.".into());
    };
    if name != "title" {
        return Err("Invalid action field.".into());
    }
    if title.len() > max_bytes {
        return Err("Title is too long.".into());
    }
    Ok(title.clone())
}

impl State {
    fn action_offers(&self) -> Option<cambium::SurfaceActions> {
        let panel = self.panel.as_ref()?;
        if panel.busy() {
            return None;
        }
        let data = panel.update.data.as_ref()?;
        let record = self.focused.as_ref()?.parse::<uuid::Uuid>().ok()?;
        let offers = data
            .record_actions
            .iter()
            .filter(|offer| offer.record == record && offer.action == "rename")
            .map(|offer| cambium::SurfaceActionOffer {
                id: offer.action.clone(),
                label: "Rename".into(),
                explanation: "Ask the graph owner to rename this record.".into(),
                submit_label: "Rename".into(),
                fields: vec![cambium::SurfaceActionField {
                    name: "title".into(),
                    label: "Title".into(),
                    description: String::new(),
                    required: false,
                    input: cambium::SurfaceActionInput::Text {
                        max_bytes: offer.max_bytes,
                    },
                }],
            })
            .collect();
        Some(cambium::SurfaceActions {
            target: format!("{}:{}", self.action_generation, panel.action_generation),
            offers,
            status: panel.update.status.clone(),
        })
    }

    fn submit_record_action(
        &mut self,
        submission: cambium::SurfaceActionSubmission,
    ) -> Result<(), String> {
        let actions = self
            .action_offers()
            .ok_or("The record changed. Reopen the action.")?;
        if submission.target != actions.target || submission.action != "rename" {
            return Err("The record changed. Reopen the action.".into());
        }
        let offer = actions
            .offers
            .iter()
            .find(|offer| offer.id == submission.action)
            .ok_or("Action no longer offered.")?;
        let cambium::SurfaceActionInput::Text { max_bytes } = &offer.fields[0].input else {
            return Err("Invalid action form.".into());
        };
        let title = rename_title(&submission.values, *max_bytes)?;
        let id = self
            .focused
            .as_ref()
            .ok_or("Record no longer focused.")?
            .parse()
            .map_err(|_| "Invalid record.")?;
        let panel = self.panel.as_mut().ok_or("Graph unavailable.")?;
        let edit = panel
            .update
            .data
            .as_ref()
            .ok_or("Graph unavailable.")?
            .edit(graphshell_host::coop::Operation::Rename { id, title });
        if !panel.send(worker::Command::Edit(edit)) {
            return Err("Co-op worker stopped.".into());
        }
        self.action_generation = uuid::Uuid::new_v4();
        Ok(())
    }

    fn request(&mut self, request: MereViewRequest) {
        match request {
            MereViewRequest::Activate(key) if self.cards.contains_key(&key) => {
                if self.focused.as_ref() != Some(&key) {
                    self.action_generation = uuid::Uuid::new_v4();
                }
                self.focused = Some(key);
            },
            MereViewRequest::Layout(layout) => {
                self.model.layout = layout;
                self.view.lay_out(&self.model, self.size.0, self.size.1);
            },
            _ => {},
        }
    }

    fn refresh(&mut self) {
        let Some(panel) = self.panel.as_mut() else {
            return;
        };
        if !panel.drain() {
            return;
        }
        let layout = self.model.layout.clone();
        if let Some(data) = &panel.update.data {
            let (model, cards) = worker::guest_reading(data, &panel.documents);
            self.view.set_placements(panel.documents.placements());
            if let Some(key) = panel.documents.focused(data) {
                self.focused = Some(key.clone());
                self.view.focused = Some(key);
            }
            self.model = model;
            self.cards = cards;
            if self
                .focused
                .as_ref()
                .is_some_and(|key| !self.cards.contains_key(key))
            {
                self.focused = None;
            }
            if self
                .view
                .focused
                .as_ref()
                .is_some_and(|key| !self.cards.contains_key(key))
            {
                self.view.focused = None;
            }
            if self
                .view
                .hovered
                .as_ref()
                .is_some_and(|key| !self.cards.contains_key(key))
            {
                self.view.hovered = None;
            }
        } else {
            self.model = MereViewModel {
                title: LABEL.into(),
                status: ViewStatus::Unavailable(StatusNote {
                    message: panel.update.status.clone(),
                    action: None,
                }),
                ..Default::default()
            };
            self.cards.clear();
            self.focused = None;
            self.view = MereViewState::default();
        }
        self.model.layout = layout;
    }

    fn mere_view(&self) -> MereView<'_> {
        MereView {
            model: &self.model,
            state: &self.view,
            leaf_key: GRAPH_LEAF,
            width: self.size.0,
            height: self.size.1,
        }
    }

    fn record(&self) -> Option<&PortableCardV1> {
        self.cards.get(self.focused.as_ref()?)
    }

    fn control_context(&self) -> controls::Context {
        controls::Context {
            attached: None,
            focused: self.focused.as_deref().and_then(|key| key.parse().ok()),
            busy: false,
        }
    }
}

#[cfg(test)]
#[path = "guest/action_tests.rs"]
mod action_tests;

fn view(state: &State) -> Child<State> {
    let controls = state.panel.is_some().then(|| {
        el(
            "div",
            controls::view(
                state,
                |state: &State| state.panel.as_ref(),
                |state: &mut State| state.panel.as_mut(),
                State::control_context,
            ),
        )
        .attr("class", "graph-coop-guest-controls")
    });
    let graph = mere_view::mere_view(
        state.mere_view(),
        |state: &mut State, event| {
            state
                .view
                .apply_and_lay_out(event, &state.model, state.size.0, state.size.1)
        },
        State::request,
    );

    let record = state.record();
    let detail = matches!(state.model.status, ViewStatus::Ready).then(|| {
        let title = record.map_or("Select a record to see its details.", |card| &card.title);
        let fields: Vec<Child<State>> = record
            .into_iter()
            .flat_map(|card| &card.values)
            .map(|field| {
                Box::new(el("p", format!("{}: {}", field.label, field.value))) as Child<State>
            })
            .collect();
        el("section", (el("h3", title.to_owned()), fields))
            .attr("class", "resident-graph-detail")
            .attr("aria-label", "Record details")
            .attr("role", "region")
    });
    let observation = controls::observe(
        state.panel.as_ref(),
        &state.model,
        state.focused.as_deref(),
        record,
    );
    Box::new(
        el("div", (controls, graph, detail))
            .attr("class", "resident-graph")
            .attr("data-coop-observation", observation),
    )
}
