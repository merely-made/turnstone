mod compose;

use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, PointerClick, button, el,
    setting_row,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;
use cartography::canvas::controls::CanvasCommand;
use cartography::canvas::physics_controls::{SPEED_PRESETS, TwoLawGrouping, TwoLawMix, TwoStageSchedule};
use cartography::canvas::physics_form::{Control, FieldId, PhysicsForm, Readback};
use cartography::canvas::{CANVAS_LAYOUT_STRATEGIES, PhysicsOverlay};
use surface_api::settings::{
    SettingControl, SettingMovement, SettingMutability, SettingOption, SettingScope,
    SettingSecurity, SettingSpec, SettingValue,
};

use crate::action::Action;
use crate::app::App;

pub const FREE_LAYOUT_ID: &str = "free";

const VERBS: [CanvasCommand; 8] = [
    CanvasCommand::ResetToSeed,
    CanvasCommand::SetSeed,
    CanvasCommand::RestoreRecipeSeed,
    CanvasCommand::ToggleForegroundPin,
    CanvasCommand::DismissRetained,
    CanvasCommand::GrowTiles,
    CanvasCommand::ShrinkTiles,
    CanvasCommand::ToggleTerritory,
];

#[derive(Clone, Debug, PartialEq)]
pub enum ArrangeIntent {
    Named(crate::panes::named::Command),
    Minimum(crate::panes::minimums::Change),
    SetLayout(String),
    Verb(CanvasCommand),
    SetRole(String),
    SetRoleGroups(String),
    SetSpeed(String),
    ApplyMix(TwoLawMix),
    ApplyGrouping(TwoLawGrouping),
    ApplySchedule(TwoStageSchedule),
    UseSingleLaw,
    SetLaw(String),
    SetOverlay {
        id: String,
        on: bool,
    },
    SetKindSource(String),
    SetMassSource(String),
    SetDepthSource(String),
    ApplyProfile(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Choice {
    named: crate::panes::named::Controls,
    minimums: crate::panes::minimums::Controls,
    layout: String,
    readback: Readback,
    status: Option<String>,
    refusal: Option<String>,
    saved_seed: bool,
    regions: usize,
    field_summary: String,
}

struct ArrangeState {
    choice: Choice,
    form: PhysicsForm,
    form_note: String,
    viewport_w: f32,
    viewport_h: f32,
}

type ArrangeView = Box<dyn AnyView<ArrangeState, ArrangeIntent, GenetCtx, GenetElement>>;
type ArrangeRunner =
    GenetAppRunner<ArrangeState, fn(&ArrangeState) -> ArrangeView, ArrangeView, ArrangeIntent>;

pub struct ArrangePane {
    dom: DomHandle,
    runner: ArrangeRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

#[cfg(test)]
#[path = "arrange_pane/tests.rs"]
mod tests;

#[path = "arrange_pane/arrange_intent_into_action.rs"]
mod arrange_intent_into_action;
#[path = "arrange_pane/field_option.rs"]
mod field_option;
#[path = "arrange_pane/impl_cambium_action_for_arrange_intent.rs"]
mod impl_cambium_action_for_arrange_intent;
use field_option::field_option;
#[path = "arrange_pane/field_label.rs"]
mod field_label;
use field_label::field_label;
#[path = "arrange_pane/arrange_rows.rs"]
mod arrange_rows;
#[path = "arrange_pane/choice_of.rs"]
mod choice_of;
pub use arrange_rows::arrange_rows;
#[path = "arrange_pane/spec.rs"]
mod spec;
use spec::spec;
#[path = "arrange_pane/choice_control.rs"]
mod choice_control;
use choice_control::choice_control;
#[path = "arrange_pane/catalog_options.rs"]
mod catalog_options;
use catalog_options::catalog_options;
#[path = "arrange_pane/choice_row.rs"]
mod choice_row;
use choice_row::choice_row;
#[path = "arrange_pane/section.rs"]
mod section;
use section::section;
#[path = "arrange_pane/scene_button.rs"]
mod scene_button;
use scene_button::scene_button;
#[path = "arrange_pane/apply_button.rs"]
mod apply_button;
use apply_button::apply_button;
#[path = "arrange_pane/arrange_view.rs"]
mod arrange_view;
use arrange_view::arrange_view;
#[path = "arrange_pane/physics_refusal_tree.rs"]
mod physics_refusal_tree;
pub(crate) use physics_refusal_tree::physics_refusal_tree;
#[path = "arrange_pane/arrange_pane_new.rs"]
mod arrange_pane_new;
#[path = "arrange_pane/impl_default_for_arrange_pane.rs"]
mod impl_default_for_arrange_pane;

#[cfg(test)]
#[path = "arrange_pane/identity_tests.rs"]
mod identity_tests;
