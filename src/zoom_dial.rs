//! A pane with a dial for the zoom of the page in use. It shows what the app tells it and asks
//! the app for changes; the app checks each ask and owns the zoom.

use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    DomHandle, GenetAppRunner, GenetCtx, GenetElement, LeafSignal, RetainedSurfaceSession,
    RunnerSurfaceSession, View, custom_leaf, el, focusable_if, on_leaf,
};
use sprigging::{Dial, DialColors, DialTurn, LeafPhase, LeafRegistry, Size};
use surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId, SurfaceSourceShape,
};

use crate::action::{Action, PageZoomAsk};
use crate::app::{App, PAGE_ZOOM_LADDER, ZoomReading, ZoomSubject, page_zoom_percent};
use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SerializedSource, SourceRef, SourceSchemaId};

pub(crate) use crate::application::kind::zoom_dial::{LABEL, PANE_KIND, SOURCE_SCHEMA};

const DIAL: u32 = 176;

const CSS: &str = "
.zoom-dial { box-sizing: border-box; display: flex; flex-wrap: wrap; gap: 12px 16px; padding: 16px; color: var(--tabard-color-text, #e0e6ee); }
.zoom-dial-words { flex: 0 1 200px; min-width: 0; }
.zoom-dial h1 { font-size: 16px; margin: 0; overflow-wrap: anywhere; }
.zoom-dial p { margin: 8px 0 0; }
.zoom-dial-next { min-height: 20px; color: var(--tabard-color-text-muted, #a5afbd); }
";

/// The dial follows the page in use.
pub(crate) fn source() -> PaneSource {
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload: serde_json::json!({ "page": "in-use" }),
        },
    })
}

struct Ask {
    subject: ZoomSubject,
    ask: PageZoomAsk,
}

#[derive(Default)]
struct Shared {
    reading: Option<ZoomReading>,
    colors: DialColors,
    asks: Vec<Ask>,
}

/// Where the app leaves readings for the open dials, and they leave what they ask for.
#[derive(Clone, Default)]
pub(crate) struct Desk(Rc<RefCell<Shared>>);

impl Desk {
    pub(crate) fn publish(&self, reading: Option<ZoomReading>, colors: DialColors) {
        let mut shared = self.0.borrow_mut();
        shared.reading = reading;
        shared.colors = colors;
    }

    /// What the dials asked for, as long as the page they asked about is still the one in use.
    pub(crate) fn take_actions(&self, app: &mut App) -> Vec<Action> {
        let asks = std::mem::take(&mut self.0.borrow_mut().asks);
        let now = (!asks.is_empty())
            .then(|| app.zoom_reading().map(|reading| reading.subject))
            .flatten();
        asks.into_iter()
            .filter_map(|Ask { subject, ask }| {
                if now.as_ref() == Some(&subject) {
                    return Some(Action::PageZoomSet {
                        target: subject.target,
                        ask,
                    });
                }
                app.note_page_zoom_refusal("the page changed before the dial was released");
                None
            })
            .collect()
    }
}

fn percent(scale: f32) -> u32 {
    page_zoom_percent(Some(scale))
}

fn readout(reading: Option<&ZoomReading>) -> String {
    let Some(reading) = reading.filter(|reading| reading.offered) else {
        return "This page's zoom can't be changed".into();
    };
    let asked = percent(reading.requested);
    match reading.confirmed {
        None => format!("{asked}% requested"),
        Some(zoom) if reading.pending() => {
            format!("{asked}% requested, {}% applied before", percent(zoom.applied))
        },
        Some(zoom) => format!("{asked}% requested, {}% applied", percent(zoom.applied)),
    }
}

struct State {
    desk: Desk,
    reading: Option<ZoomReading>,
    colors: DialColors,
    /// The page the drag began on.
    held: Option<ZoomSubject>,
    preview: Option<usize>,
    /// The leaf's key. Another page gets another dial, which ends a drag on the old one.
    dial: u64,
}

impl State {
    fn stale(&self) -> bool {
        let shared = self.desk.0.borrow();
        (&shared.reading, &shared.colors) != (&self.reading, &self.colors)
    }

    fn refresh(&mut self) {
        let shared = self.desk.0.borrow();
        let subject = |reading: &Option<ZoomReading>| {
            reading.as_ref().map(|reading| reading.subject.clone())
        };
        if subject(&self.reading) != subject(&shared.reading) {
            self.dial += 1;
        }
        self.reading.clone_from(&shared.reading);
        self.colors = shared.colors;
    }

    fn offered(&self) -> bool {
        self.reading.as_ref().is_some_and(|reading| reading.offered)
    }

    fn turned(&mut self, signal: &LeafSignal) {
        if matches!(signal.phase, LeafPhase::Cancel(_)) {
            self.held = None;
            self.preview = None;
            return;
        }
        let Some(turn) = signal.get::<DialTurn>() else {
            return;
        };
        let shown = || self.reading.as_ref().map(|reading| reading.subject.clone());
        let ask = match *turn {
            DialTurn::Held => {
                self.held = shown();
                return;
            },
            DialTurn::To(stop) if signal.phase == LeafPhase::Update => {
                self.preview = Some(stop);
                return;
            },
            DialTurn::To(stop) => Some(PageZoomAsk::To(stop)),
            DialTurn::Up => Some(PageZoomAsk::In),
            DialTurn::Down => Some(PageZoomAsk::Out),
            DialTurn::Unmoved => None,
        };
        self.preview = None;
        if let Some((subject, ask)) = self.held.take().or_else(shown).zip(ask) {
            self.desk.0.borrow_mut().asks.push(Ask { subject, ask });
        }
    }

    fn next(&self) -> String {
        match self.preview {
            Some(stop) => format!("Release for {}%", percent(PAGE_ZOOM_LADDER[stop])),
            None if self.offered() && self.reading.as_ref().is_some_and(ZoomReading::pending) => {
                "Waiting for the page".into()
            },
            None => String::new(),
        }
    }

    fn paint(&self, leaves: &mut LeafRegistry<u64>) {
        leaves.retain(|key| *key == self.dial);
        if !leaves.contains(&self.dial) {
            let stops = PAGE_ZOOM_LADDER.map(|rung| f64::from(percent(rung)));
            let side = DIAL as f32;
            let size = Size {
                width: side,
                height: side,
            };
            leaves.insert(self.dial, Box::new(Dial::new(stops.to_vec(), size)));
        }
        let Some(dial) = leaves.get_mut_as::<Dial>(&self.dial) else {
            return;
        };
        let reading = self.reading.as_ref().filter(|reading| reading.offered);
        let shown = |scale| f64::from(percent(scale));
        dial.set_reading(
            reading.map_or(100.0, |reading| shown(reading.requested)),
            reading
                .and_then(|reading| reading.confirmed)
                .map(|zoom| shown(zoom.applied)),
        );
        dial.set_colors(self.colors);
        let said = readout(self.reading.as_ref());
        dial.set_text(match self.next() {
            next if next.is_empty() => said,
            next => format!("{next}. {said}"),
        });
    }
}

fn view(
    state: &State,
) -> impl View<State, (), GenetCtx, Element = GenetElement> + use<> {
    let name = state
        .reading
        .as_ref()
        .map_or_else(|| "No page in use".into(), |reading| reading.name.clone());
    let offered = state.offered();
    let dial = custom_leaf::<State, ()>(state.dial, DIAL, DIAL)
        .attr("role", "slider")
        .attr("aria-label", "Page zoom")
        .attr("aria-disabled", if offered { "false" } else { "true" });
    el(
        "section",
        (
            el(
                "div",
                (
                    el("h1", name),
                    el("p", readout(state.reading.as_ref())).attr("class", "zoom-dial-reading"),
                    el("p", state.next()).attr("class", "zoom-dial-next"),
                ),
            )
            .attr("class", "zoom-dial-words"),
            focusable_if(
                on_leaf(dial, |state: &mut State, signal| state.turned(&signal)),
                offered,
            ),
        ),
    )
    .attr("class", "zoom-dial")
}

pub(crate) struct Provider {
    desk: Desk,
    kind: PaneKindId,
    schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
}

impl Provider {
    pub(crate) fn new(desk: Desk) -> Self {
        Self {
            desk,
            kind: PaneKindId::new(PANE_KIND),
            schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SOURCE_SCHEMA),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
        }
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
        CSS
    }

    fn admit(
        &self,
        from: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        if *from != source() {
            return Err(SurfaceAdmissionError::InvalidPayload {
                schema: self.schema.clone(),
                message: "A zoom dial follows the page in use.".into(),
            });
        }
        let mut state = State {
            desk: self.desk.clone(),
            reading: None,
            colors: DialColors::default(),
            held: None,
            preview: None,
            dial: 1,
        };
        state.refresh();
        Ok(Box::new(
            RunnerSurfaceSession::new(
                self.descriptor.clone(),
                GenetAppRunner::new(dom, view, state),
                |_: &State| SurfaceAvailability::Available,
                |_, _| {},
                |(): ()| Vec::new(),
            )
            .with_poll(State::stale, State::refresh)
            .with_leaf_painter(LeafRegistry::new(), State::paint),
        ))
    }
}

#[cfg(test)]
#[path = "zoom_dial/tests.rs"]
mod tests;
