use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DetailRow, DetailSection, DomHandle, GenetCtx, GenetElement, PointerClick, RadioGroup,
    RadioOption, TextInput, button, detail_panel, el, lens, map_message_result, radio_options,
    text_field_typed,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::app::App;
use crate::inspector_view::{
    InspectorSection, LinkedPage, inspector_member, inspector_sections_for_pane, linked_pages,
};

#[derive(Clone, Debug, PartialEq)]
pub enum InspectorIntent {
    RecordAction {
        source: crate::panes::PaneId,
        admission: uuid::Uuid,
        submission: cambium::SurfaceActionSubmission,
    },
    Binding(crate::pane_binding::BindingIntent),
    ClipToKnot {
        offer: uuid::Uuid,
    },
    NewResearchNote,
    OpenResearchNote,
    ChooseResearchNote {
        choice: crate::app::research_note_arms::NoteChoice,
    },
    CaptureSourceDocument {
        target: crate::source_capture::SourceCaptureTarget,
    },
    InspectIdentity {
        source: crate::saved_sources::KeptSource,
        keep_documents: bool,
    },
    SetViewer {
        member: uuid::Uuid,
        viewer: Option<String>,
    },
    PeekLinkedPage(crate::focus_card::Target),
    ShowConnection(crate::connection_answer::Command),
}

struct InspectorState {
    actions: Option<(crate::panes::PaneId, uuid::Uuid, cambium::SurfaceActions)>,
    action_draft: Option<(
        crate::panes::PaneId,
        uuid::Uuid,
        String,
        cambium::SurfaceActionOffer,
    )>,
    action_inputs: Vec<TextInput>,
    action_choices: Vec<Option<String>>,
    action_status: String,
    binding: crate::pane_binding::BindingViewState,
    sections: Vec<InspectorSection>,
    linked_pages: Option<Vec<LinkedPage>>,
    linked_pages_start: usize,
    connection_question: Option<crate::connection_answer::Command>,
    member: Option<uuid::Uuid>,
    radio: RadioGroup,
    viewer_options: Vec<crate::inspector_controls::ViewerOption>,
    viewer_expanded: bool,
    research_expanded: bool,
    show_empty_fields: bool,
    clip_target: Option<String>,
    clip_offer: Option<uuid::Uuid>,
    clip_status: String,
    saved_passage: bool,
    note_choice: Option<crate::app::research_note_arms::NoteChoice>,
    source_target: Option<crate::source_capture::SourceCaptureTarget>,
    identity_source: Option<crate::saved_sources::KeptSource>,
    identity_keep_documents: bool,
    identity_report: Option<crate::identity_inspection::Report>,
    source_status: String,
    source_unavailable: String,
    viewport_w: f32,
    viewport_h: f32,
}

type InspectorView = Box<dyn AnyView<InspectorState, InspectorIntent, GenetCtx, GenetElement>>;
type InspectorRunner = cambium::GenetAppRunner<
    InspectorState,
    fn(&InspectorState) -> InspectorView,
    InspectorView,
    InspectorIntent,
>;

pub struct InspectorPane {
    admission: uuid::Uuid,
    dom: DomHandle,
    runner: InspectorRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

#[cfg(test)]
mod tests;

#[path = "inspector_pane/impl_cambium_action_for_inspector_intent.rs"]
mod impl_cambium_action_for_inspector_intent;
#[path = "inspector_pane/viewer_radio_options.rs"]
mod viewer_radio_options;
use viewer_radio_options::viewer_radio_options;
#[path = "inspector_pane/linked_pages_view.rs"]
mod linked_pages_view;
use linked_pages_view::linked_pages_view;
#[path = "inspector_pane/inspector_pane_view.rs"]
mod inspector_pane_view;
use inspector_pane_view::inspector_pane_view;
#[path = "inspector_pane/inspector_pane_admission.rs"]
mod inspector_pane_admission;
