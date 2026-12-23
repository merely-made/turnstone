use std::{collections::HashMap, hash::Hash};

use genet_livery::{
    Device, InteractionStates, LiveryLayout, LiveryPaintList, StylePlane, StyleSet, TextSystem,
    emit_paint_list_with_text_system_scrolled_with_images, layout_with_text_system, resolve_styles,
};
use genet_scripted_dom::{NodeId as DomNodeId, ScriptedDom};
use layout_dom_api::{
    AttributeView, LayoutDom, LayoutDomMut, LocalName, Namespace, NodeKind, QualName,
};
use cartography::canvas::Canvas;
use paint_list_api::{DeviceIntSize, PaintCmd, PaintList};
use paint_list_render::{CompositeLayer, composite_paint_layers};
use uuid::Uuid;

pub(crate) fn authored_dom_key(dom: &ScriptedDom, node: DomNodeId) -> Option<&str> {
    ["data-key", "data-tabkey", "id"].into_iter().find_map(|name| {
        dom.attribute(
            node,
            &Namespace::default(),
            &LocalName::from(name),
        )
        .filter(|key| !key.is_empty())
    })
}

thread_local! {
    static CHROME_ROW_METRICS: std::cell::RefCell<Option<(f32, (f32, f32))>> =
        const { std::cell::RefCell::new(None) };
}

#[path = "ui/omnibar_state.rs"]
mod omnibar_state;
pub use omnibar_state::{AddressPage, ContextPalette, OmnibarState};

pub(crate) const CHROME_SHEET: &str = include_str!(concat!(env!("OUT_DIR"), "/chrome.css"));

pub struct PaneScroll {
    offset: (f32, f32),
    rows: Option<(f32, f32)>,
    fade: cambium_winit::ScrollbarFade<()>,
}

struct LiverySnapshot<Id> {
    styles: StylePlane<Id>,
    fragments: LiveryLayout<Id>,
    text: TextSystem,
    content_extent: (f32, f32),
}

type NodeRect = (f32, f32, f32, f32);

pub(crate) type InlineLayoutHandle = std::rc::Rc<std::cell::RefCell<RetainedLayout>>;
pub struct RetainedLayout {
    inline_leaves: HashMap<u64, Vec<paint_list_api::PaintCmd>>,
    native_sources: HashMap<u64, Vec<PaintCmd>>,
    native_paint: Option<NativePaintMemo>,
    focus_highlight: Option<DomNodeId>,
    inline_scroll_root: Option<DomNodeId>,
    inline_bar: Option<DomNodeId>,
    root: Option<DomNodeId>,
    mutation_cursor: u64,
    inline: Option<(std::rc::Weak<std::cell::RefCell<RetainedLayout>>, DomNodeId)>,
    snapshot: Option<LiverySnapshot<DomNodeId>>,
    size: (u32, u32),
    scale: f32,
    laid_at: f32,
    sheet: String,
    rebuilds: u32,
    viewport_scroll: (f32, f32),
    element_scroll: HashMap<DomNodeId, (f32, f32)>,
    projections: std::cell::RefCell<HashMap<DomNodeId, ProjectionMemo>>,
}

struct NativePaintMemo {
    identity: std::rc::Rc<()>,
    viewport_scroll: (f32, f32),
    element_scroll: HashMap<DomNodeId, (f32, f32)>,
    inline_leaves: HashMap<u64, Vec<PaintCmd>>,
    translated: paint_list_render::TranslatedDisplayList,
}

struct ProjectionMemo {
    key: ProjectionKey,
    projection: std::rc::Rc<document_session_api::DocumentA11yProjection>,
}

#[cfg(test)]
pub(crate) use projection_work_tests::count_semantic_probes;

#[derive(PartialEq)]
struct ProjectionKey {
    dom: u64,
    focus: Option<DomNodeId>,
    scale: u32,
    viewport_scroll: (u32, u32),
    element_scroll: Vec<(u64, u32, u32)>,
}

struct SubtreeView<'a, D: LayoutDom> {
    dom: &'a D,
    root: D::NodeId,
}

pub struct RetainedSubtreeLayout {
    snapshot: Option<LiverySnapshot<DomNodeId>>,
    size: (u32, u32),
    scale: f32,
    laid_at: f32,
    sheet: String,
    dirty: bool,
    rebuilds: u32,
    mutation_cursor: u64,
    element_scroll: HashMap<DomNodeId, (f32, f32)>,
    focus_ring: Option<DomNodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElementScroll {
    Outside,
    Moved,
    Boundary,
}

pub use crate::panes::CAMBIUM_SHEET;

pub const SEAM_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0343,
    g: 0.0483,
    b: 0.0930,
    a: 1.0,
};

pub const TABLIST_HEIGHT: f32 = cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT;

#[cfg(test)]
#[path = "ui/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ui/scroll_tests.rs"]
mod scroll_tests;

#[cfg(test)]
#[path = "ui/retained_layout_tests.rs"]
mod retained_layout_tests;

#[cfg(test)]
#[path = "ui/contributed_projection_tests.rs"]
mod contributed_projection_tests;

#[cfg(test)]
#[path = "ui/projection_work_tests.rs"]
mod projection_work_tests;

#[cfg(test)]
#[path = "ui/chrome_row_width.rs"]
mod chrome_row_width;
#[cfg(test)]
pub(crate) use chrome_row_width::chrome_row_width;
#[path = "ui/chrome_card_row_metrics.rs"]
mod chrome_card_row_metrics;
use chrome_card_row_metrics::chrome_card_row_metrics;
#[path = "ui/ordinary_chrome_row_metrics.rs"]
mod ordinary_chrome_row_metrics;
pub(crate) use ordinary_chrome_row_metrics::ordinary_chrome_row_metrics;
#[path = "ui/chrome_review_row_extra_height.rs"]
mod chrome_review_row_extra_height;
pub(crate) use chrome_review_row_extra_height::chrome_review_row_extra_height;
#[path = "ui/visible_row_limit.rs"]
mod visible_row_limit;
pub use visible_row_limit::visible_row_limit;
#[path = "ui/visible_row_limit_with_extra_height.rs"]
mod visible_row_limit_with_extra_height;
pub(crate) use visible_row_limit_with_extra_height::visible_row_limit_with_extra_height;
#[path = "ui/impl_std_fmt_debug_for_micron.rs"]
mod impl_std_fmt_debug_for_micron;
#[path = "ui/impl_std_fmt_debug_for_omnibar.rs"]
mod impl_std_fmt_debug_for_omnibar;
#[path = "ui/focus_ring.rs"]
mod focus_ring;
#[path = "ui/omnibar_state_selection.rs"]
mod omnibar_state_selection;
#[path = "ui/field_holds_lines.rs"]
mod field_holds_lines;
pub(crate) use field_holds_lines::field_holds_lines;
#[path = "ui/place_prompt_hint.rs"]
mod place_prompt_hint;
#[cfg(test)]
#[path = "ui/recompute_suggestions.rs"]
mod recompute_suggestions;
#[cfg(test)]
pub use recompute_suggestions::recompute_suggestions;
#[path = "ui/page_search.rs"]
mod page_search;
pub use page_search::PageSearch;
#[path = "ui/recompute_suggestions_with_limit.rs"]
mod recompute_suggestions_with_limit;
pub use recompute_suggestions_with_limit::recompute_suggestions_with_limit;
#[path = "ui/normalize_address.rs"]
mod normalize_address;
pub use normalize_address::normalize_address;
#[path = "ui/themed_sheet.rs"]
mod themed_sheet;
use themed_sheet::themed_sheet;
#[path = "ui/chrome_sheet.rs"]
mod chrome_sheet;
pub(crate) use chrome_sheet::chrome_sheet;
#[path = "ui/cambium_sheet.rs"]
mod cambium_sheet;
pub(crate) use cambium_sheet::cambium_sheet;
#[path = "ui/ime_cursor_area_at.rs"]
mod ime_cursor_area_at;
pub use ime_cursor_area_at::ime_cursor_area_at;
#[path = "ui/pane_scene.rs"]
mod pane_scene;
pub use pane_scene::pane_scene;
#[path = "ui/finish_scene.rs"]
mod finish_scene;
use finish_scene::finish_scene;
#[path = "ui/impl_default_for_pane_scroll.rs"]
mod impl_default_for_pane_scroll;
#[path = "ui/pane_scroll_new.rs"]
mod pane_scroll_new;
#[path = "ui/walk_dom.rs"]
mod walk_dom;
use walk_dom::walk_dom;
#[path = "ui/content_extent.rs"]
mod content_extent;
use content_extent::content_extent;
#[path = "ui/build_livery_snapshot.rs"]
mod build_livery_snapshot;
use build_livery_snapshot::build_livery_snapshot;
#[path = "ui/paint_snapshot.rs"]
mod paint_snapshot;
#[cfg(test)]
pub(crate) use paint_snapshot::count_paint_calls;
use paint_snapshot::paint_snapshot;
#[path = "ui/node_transform_translation.rs"]
mod node_transform_translation;
use node_transform_translation::node_transform_translation;
#[path = "ui/accumulated_translation.rs"]
mod accumulated_translation;
use accumulated_translation::accumulated_translation;
#[path = "ui/ancestor_scroll.rs"]
mod ancestor_scroll;
use ancestor_scroll::ancestor_scroll;
#[path = "ui/snapshot_node_rect.rs"]
mod snapshot_node_rect;
use snapshot_node_rect::snapshot_node_rect;
#[path = "ui/intersect_rect.rs"]
mod intersect_rect;
use intersect_rect::intersect_rect;
#[path = "ui/snapshot_visible_rect.rs"]
mod snapshot_visible_rect;
use snapshot_visible_rect::snapshot_visible_rect;
#[path = "ui/snapshot_hit_test.rs"]
mod snapshot_hit_test;
use snapshot_hit_test::snapshot_hit_test;
#[path = "ui/clamp_scroll.rs"]
mod clamp_scroll;
use clamp_scroll::clamp_scroll;
#[path = "ui/append_scrollbars.rs"]
mod append_scrollbars;
use append_scrollbars::append_scrollbars;
#[path = "ui/clean_scale.rs"]
mod clean_scale;
pub(crate) use clean_scale::clean_scale;
#[path = "ui/logical_size.rs"]
mod logical_size;
pub(crate) use logical_size::logical_size;
#[path = "ui/composite.rs"]
mod composite;
#[path = "ui/impl_default_for_retained_layout.rs"]
mod impl_default_for_retained_layout;
#[path = "ui/retained_layout_hit_test_scrolled.rs"]
mod retained_layout_hit_test_scrolled;
#[path = "ui/retained_layout_new.rs"]
mod retained_layout_new;
#[path = "ui/retained_layout_scroll_element.rs"]
mod retained_layout_scroll_element;
#[path = "ui/retained_layout_visible_rect.rs"]
mod retained_layout_visible_rect;
use composite::composite;
#[path = "ui/composite_resources.rs"]
mod composite_resources;
use composite_resources::composite_resources;
#[cfg(test)]
#[path = "ui/scene_from_dom_scrolled.rs"]
mod scene_from_dom_scrolled;
#[cfg(test)]
pub use scene_from_dom_scrolled::scene_from_dom_scrolled;
#[cfg(test)]
#[path = "ui/hit_test_scrolled.rs"]
mod hit_test_scrolled;
#[cfg(test)]
pub use hit_test_scrolled::hit_test_scrolled;
#[path = "ui/scene_from_dom.rs"]
mod scene_from_dom;
pub use scene_from_dom::scene_from_dom;
#[cfg(test)]
#[path = "ui/livery_paint_list.rs"]
mod livery_paint_list;
#[cfg(test)]
use livery_paint_list::livery_paint_list;
#[cfg(test)]
#[path = "ui/node_rect.rs"]
mod node_rect;
#[cfg(test)]
pub(crate) use node_rect::node_rect;
#[cfg(test)]
#[path = "ui/hit_test.rs"]
mod hit_test;
#[cfg(test)]
pub(crate) use hit_test::hit_test;
#[path = "ui/impl_d_layout_dom_layout.rs"]
mod impl_d_layout_dom_layout;
#[path = "ui/impl_default_for_retained_subtree_layout.rs"]
mod impl_default_for_retained_subtree_layout;
#[path = "ui/retained_subtree_layout_selector_point.rs"]
mod retained_subtree_layout_selector_point;
#[cfg(test)]
#[path = "ui/subtree_node_rect.rs"]
mod subtree_node_rect;
#[path = "ui/subtree_view_a_d_new.rs"]
mod subtree_view_a_d_new;
#[cfg(test)]
pub(crate) use subtree_node_rect::subtree_node_rect;
#[path = "ui/custom_leaf_key.rs"]
mod custom_leaf_key;
use custom_leaf_key::custom_leaf_key;
#[path = "ui/qual.rs"]
mod qual;
use qual::qual;
#[path = "ui/cambium_shell_sheet.rs"]
mod cambium_shell_sheet;
pub(crate) use cambium_shell_sheet::{cambium_pane_sheet, cambium_shell_sheet};
#[path = "ui/max_node_matches.rs"]
mod max_node_matches;
use max_node_matches::MAX_NODE_MATCHES;
#[path = "ui/card_w.rs"]
mod card_w;
pub(crate) use card_w::CARD_W;
#[path = "ui/card_top.rs"]
mod card_top;
pub(crate) use card_top::CARD_TOP;
#[cfg(test)]
#[path = "ui/row_text_budget.rs"]
mod row_text_budget;
#[cfg(test)]
pub(crate) use row_text_budget::ROW_TEXT_BUDGET;
#[path = "ui/card_bottom_margin.rs"]
mod card_bottom_margin;
pub(crate) use card_bottom_margin::CARD_BOTTOM_MARGIN;
#[path = "ui/min_visible_rows.rs"]
mod min_visible_rows;
use min_visible_rows::MIN_VISIBLE_ROWS;
#[path = "ui/suggestion.rs"]
mod suggestion;
pub use suggestion::Suggestion;
#[path = "ui/web_search.rs"]
pub mod web_search;
#[path = "ui/smolweb_input_prompt.rs"]
mod smolweb_input_prompt;
pub use smolweb_input_prompt::SmolwebInputPrompt;
#[path = "ui/smolweb_submission_protocol.rs"]
mod smolweb_submission_protocol;
pub use smolweb_submission_protocol::SmolwebSubmissionProtocol;
#[path = "ui/smolweb_submission_stage.rs"]
mod smolweb_submission_stage;
pub use smolweb_submission_stage::SmolwebSubmissionStage;
#[path = "ui/micron_form_stage.rs"]
mod micron_form_stage;
pub use micron_form_stage::MicronFormStage;
#[path = "ui/micron_form_prompt.rs"]
mod micron_form_prompt;
pub use micron_form_prompt::MicronFormPrompt;
#[path = "ui/smolweb_submission_prompt.rs"]
mod smolweb_submission_prompt;
pub use smolweb_submission_prompt::SmolwebSubmissionPrompt;
#[path = "ui/smolweb_submission_result.rs"]
mod smolweb_submission_result;
pub use smolweb_submission_result::SmolwebSubmissionResult;
#[path = "ui/gemini_identity_prompt.rs"]
mod gemini_identity_prompt;
pub use gemini_identity_prompt::GeminiIdentityPrompt;
#[path = "ui/gemini_trust_prompt.rs"]
mod gemini_trust_prompt;
pub use gemini_trust_prompt::GeminiTrustPrompt;
#[path = "ui/place_prompt.rs"]
mod place_prompt;
pub use place_prompt::PlacePrompt;
#[path = "ui/omnibar_mode.rs"]
mod omnibar_mode;
pub use omnibar_mode::OmnibarMode;
