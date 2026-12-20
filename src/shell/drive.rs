use super::{NodeSessions, NodeSurfaces};
use winit::event::MouseButton;
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};

use crate::action::Action;
use crate::panes::PaneContent;

use super::Shell;

pub(super) struct PendingScenarioWait {
    condition: WaitCondition,
    remaining: u32,
}
enum WaitCondition {
    File(std::path::PathBuf),
    Status(String),
}

#[cfg(test)]
#[path = "drive/pending_wait_tests.rs"]
mod pending_wait_tests;

#[cfg(test)]
#[path = "drive/foreign_a11y_receipt_tests.rs"]
mod foreign_a11y_receipt_tests;

struct IdleDiagnosis {
    pending_fetches: bool,
    requested_content: bool,
    graph_settling: bool,
    unsettled_sessions: Vec<uuid::Uuid>,
}

#[cfg(test)]
#[path = "drive/saved_reader_probe_tests.rs"]
mod saved_reader_probe_tests;

#[path = "drive/parse_public_fixture_a11y_receipt.rs"]
mod parse_public_fixture_a11y_receipt;
#[path = "drive/coop_observation.rs"]
mod coop_observation;
pub(super) use coop_observation::PendingCoopWait;
#[path = "drive/pending_scenario_wait_file.rs"]
mod pending_scenario_wait_file;
use parse_public_fixture_a11y_receipt::parse_public_fixture_a11y_receipt;
#[path = "drive/public_fixture_a11y_receipt.rs"]
mod public_fixture_a11y_receipt;
use public_fixture_a11y_receipt::public_fixture_a11y_receipt;
#[path = "drive/focused_saved_reader_node_for.rs"]
mod focused_saved_reader_node_for;
#[path = "drive/idle_diagnosis_is_busy.rs"]
mod idle_diagnosis_is_busy;
#[path = "drive/shell_idle_diagnosis.rs"]
mod shell_idle_diagnosis;
#[path = "drive/shell_wait_frames.rs"]
mod shell_wait_frames;
#[path = "drive/shell_research_waits.rs"]
mod shell_research_waits;
use focused_saved_reader_node_for::focused_saved_reader_node_for;
pub(in crate::shell) use focused_saved_reader_node_for::focused_node;
#[path = "drive/cmp_usize.rs"]
mod cmp_usize;
#[path = "drive/impl_taproot_automatable_for_shell.rs"]
mod impl_taproot_automatable_for_shell;
#[path = "drive/a11y_lint.rs"]
mod a11y_lint;
#[path = "drive/semantic_node.rs"]
mod semantic_node;
#[path = "drive/impl_taproot_driveable_for_shell.rs"]
mod impl_taproot_driveable_for_shell;
#[path = "drive/shell_adapter_busy.rs"]
mod shell_adapter_busy;
#[path = "drive/shell_adapter_snapshot.rs"]
mod shell_adapter_snapshot;
#[path = "drive/shell_adapter_with_surfaces.rs"]
mod shell_adapter_with_surfaces;
#[path = "drive/shell_focused_saved_reader_node.rs"]
mod shell_focused_saved_reader_node;
#[path = "drive/shell_run_scenario_step.rs"]
mod shell_run_scenario_step;
#[path = "drive/shell_scenario_click_note_member.rs"]
mod shell_scenario_click_note_member;
#[path = "drive/shell_scenario_assert_focused.rs"]
mod shell_scenario_assert_focused;
#[path = "drive/shell_scenario_retained_readers.rs"]
mod shell_scenario_retained_readers;
#[path = "drive/shell_scenario_assert_no_surface.rs"]
mod shell_scenario_assert_no_surface;
use cmp_usize::cmp_usize;
#[path = "drive/cmp_f32.rs"]
mod cmp_f32;
use cmp_f32::cmp_f32;
