//! A command reference names the operation, never the last document or
//! destination. A prompt retains the showing that actually supplied the clip.
use super::{App, research_note_arms::NoteChoice};
use crate::{
    action::{Action, Effect},
    panes::PaneContent,
    reading_view::ReadTarget,
    shell_services::{EntryPrivacy, ShellEntryId, ShellInput, ShellIntent, ShellOutcome},
    surface::FocusTarget,
    ui::{OmnibarMode, OmnibarState, Suggestion},
};
use authoring_host::command::{EffectClass, Operation};
use uuid::Uuid;

fn published(id: &'static str) -> Operation {
    let contract = crate::controls::operations::notebook(id).expect("notebook operation");
    Operation {
        id,
        label: &contract.label,
        schema: &contract.input,
        effect: EffectClass::DomainTruth,
        role: &contract.role,
        output: &contract.output,
    }
}

pub(crate) static LINK: std::sync::LazyLock<Operation> =
    std::sync::LazyLock::new(|| published("knot:clip-and-link"));

pub(crate) fn operation(choose: bool) -> Operation {
    let op = published(if choose {
        "knot:choose-clip-destination"
    } else {
        "knot:clip-to-notebook"
    });
    assert_eq!(op.schema, chirograph::KNOT_CLIP_INSERT_SCHEMA_V2);
    assert_eq!(op.role, chirograph::KNOT_CLIP_INSERT_INTENT);
    op
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub entry: ShellEntryId,
    pub review: bool,
    pub choose: bool,
    pub link: bool,
    pub source: Source,
}

impl Request {
    pub(crate) fn pending(&self, app: &App) -> bool {
        app.shell_transcript()
            .entry(self.entry)
            .is_some_and(|entry| {
                entry.outcome == ShellOutcome::Pending
                    && if self.link {
                        matches!(
                            &entry.resolved_intent,
                            ShellIntent::Command {
                                action: Action::ClipAndLink,
                                ..
                            }
                        )
                    } else {
                        matches!(
                            &entry.resolved_intent,
                            ShellIntent::Command { action: Action::ClipToNotebook { choose }, .. }
                                if *choose == self.choose
                        )
                    }
            })
    }

    /// Validate the captured showing before consulting the controller.
    /// Equal text in a replacement document is not the original selection.
    pub(crate) fn check_source(
        &self,
        app: &App,
        admission: Uuid,
        current: Option<Uuid>,
        original: &inker::DocumentClip,
        capture: impl FnOnce() -> Result<inker::DocumentClip, String>,
    ) -> Result<(), String> {
        if !self.pending(app)
            || !self.source.current(app)
            || current != Some(admission)
            || capture()? != *original
        {
            return Err("The source document or selection changed. Nothing was clipped.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    showing: ReadTarget,
    pub(crate) document: NoteChoice,
    pub controller: Uuid,
}

impl Source {
    pub fn member(&self) -> Uuid {
        self.document.member
    }

    pub fn capture(app: &App) -> Option<Self> {
        let showing = app.focused_read_target().or_else(|| {
            let pane = app.active_pane?;
            (app.pane_content(pane) == Some(&PaneContent::Workbench)).then(|| {
                app.active_tile(pane)
                    .map(|view| app.read_target(pane, view))
            })?
        })?;
        Self::from_showing(app, showing)
    }

    pub(crate) fn from_showing(app: &App, showing: ReadTarget) -> Option<Self> {
        let member = app.live_document(showing);
        let controller = if app.node_uses_web_surface(showing.member) || app.is_source(showing) {
            showing.id()
        } else {
            member
        };
        let source = Self {
            showing,
            document: app.note_choice(member)?,
            controller,
        };
        source.current(app).then_some(source)
    }

    pub fn current(&self, app: &App) -> bool {
        let read = self.showing;
        let still_open = if read.detached {
            app.reading.active.get(&read.pane) == Some(&read)
        } else {
            app.workbench_for_pane(read.pane).is_some_and(|w| {
                w.has_tile(read.id()) && w.document_for_view(read.id()) == read.member
            })
        };
        // A change in keyboard focus is harmless. Check the original slot,
        // not the focused member, activity name, URL or matching text alone.
        still_open
            && app.live_document(read) == self.member()
            && app.graph_for_pane(read.pane) == Some(self.document.graph)
            && self.document.bound_note(app).is_some()
            && !app.session_load_refused()
    }
}

impl NoteChoice {
    /// The Inspector follows context. A named command instead holds its
    /// own controller admission and the exact graph-member binding.
    pub(crate) fn bound_note(&self, app: &App) -> Option<Self> {
        app.note_choice(self.member).filter(|now| {
            self.generation == now.generation
                && self.session == now.session
                && self.graph == now.graph
                && self.address == now.address
        })
    }
}

impl App {
    pub(super) fn begin_notebook_clip(&mut self, choose: bool, link: bool) -> Vec<Effect> {
        self.begin_notebook_from(choose, link, Source::capture(self))
    }

    pub(crate) fn begin_notebook_from(
        &mut self,
        choose: bool,
        link: bool,
        source: Option<Source>,
    ) -> Vec<Effect> {
        let label = if link { *LINK } else { operation(choose) }
            .label
            .to_owned();
        let entry = self.shell.record_omnibar(
            ShellInput::Redacted {
                label: "Clip".into(),
            },
            ShellIntent::Command {
                label,
                action: if link {
                    Action::ClipAndLink
                } else {
                    Action::ClipToNotebook { choose }
                },
            },
            self.fallback_shell_context(),
            EntryPrivacy::Redacted,
        );
        let Some(source) = source else {
            self.finish_notebook_clip(
                entry,
                ShellOutcome::Rejected {
                    message: "Open the source document in Read before clipping.".into(),
                },
            );
            return vec![Effect::Redraw];
        };
        vec![
            Effect::ClipToNotebook(Box::new(Request {
                entry,
                review: false,
                choose,
                link,
                source,
            })),
            Effect::Redraw,
        ]
    }

    pub(crate) fn finish_notebook_clip(&mut self, entry: ShellEntryId, outcome: ShellOutcome) {
        let Some(row) = self
            .shell
            .transcript()
            .entry(entry)
            .filter(|e| e.outcome == ShellOutcome::Pending)
        else {
            return;
        };
        // Capture and cancellation can finish before a graph offer exists.
        let outcome = if matches!(
            &row.resolved_intent,
            ShellIntent::Command {
                action: Action::ClipAndLink,
                ..
            }
        ) && !matches!(outcome, ShellOutcome::Compound { .. })
        {
            ShellOutcome::Compound {
                note: Box::new(outcome),
                link: authoring_host::Outcome::Unattempted,
            }
        } else {
            outcome
        };
        self.shell.complete(entry, outcome);
    }

    pub(crate) fn show_clip_destinations(&mut self, prompt: Uuid, labels: Vec<String>) {
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::ClipDestination { prompt, labels },
            ..Default::default()
        };
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
    }

    pub(super) fn commit_clip_destination(&mut self) -> Vec<Effect> {
        let Some(Suggestion::Act {
            action: Action::ClipDestination { prompt, index },
            ..
        }) = self.omnibar.selection().cloned()
        else {
            return vec![Effect::Redraw];
        };
        self.choose_notebook_destination(prompt, index)
    }

    pub(super) fn choose_notebook_destination(
        &mut self,
        prompt: Uuid,
        index: usize,
    ) -> Vec<Effect> {
        if !self.omnibar.open
            || !matches!(
                &self.omnibar.mode, OmnibarMode::ClipDestination { prompt: id, labels }
                if *id == prompt && index < labels.len()
            )
        {
            return vec![Effect::Redraw];
        }
        let mut effects = self.close_omnibar();
        effects.push(Effect::ClipDestination { prompt, index });
        effects
    }
}
