use std::collections::{HashMap, HashSet};

use kernel::graph::Graph;
use kernel::graph::capture::CapturedDelta;
use servitor::cascade::{Cascade, CascadeBudget, CascadeOutcome, CommittedEntry, run_cascade};
use servitor::{AuthorityProvider, Mode, ScopePath, Subject};

use crate::action::Effect;
use crate::app::App;
use crate::observe::AppEvent;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct TriggerContext {
    pub woken_by: Vec<TriggerEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TriggerEntry {
    pub seq: u64,
    pub author: String,
    pub nodes: Vec<String>,
}

const MAX_ANCESTRY_DEPTH: usize = 32;

pub const APP_SCOPE_ROOT: &str = "app";

#[cfg(test)]
#[path = "behaviors/tests.rs"]
mod tests;

#[path = "behaviors/changed_nodes.rs"]
mod changed_nodes;
pub use changed_nodes::changed_nodes;
#[path = "behaviors/touched_ids.rs"]
mod touched_ids;
#[path = "behaviors/trigger_context_is_empty.rs"]
mod trigger_context_is_empty;
pub use touched_ids::touched_ids;
#[path = "behaviors/touched_surface_ids.rs"]
mod touched_surface_ids;
use touched_surface_ids::touched_surface_ids;
#[path = "behaviors/ancestry_scopes.rs"]
mod ancestry_scopes;
pub use ancestry_scopes::ancestry_scopes;
#[path = "behaviors/app_event_scope.rs"]
mod app_event_scope;
pub use app_event_scope::app_event_scope;
#[path = "behaviors/app_entries.rs"]
mod app_entries;
use app_entries::app_entries;
#[path = "behaviors/projected_tail.rs"]
mod projected_tail;
use projected_tail::projected_tail;
#[path = "behaviors/entries_since.rs"]
mod entries_since;
pub use entries_since::entries_since;
#[path = "behaviors/binding_matches.rs"]
mod binding_matches;
use binding_matches::binding_matches;
#[path = "behaviors/routing_refused.rs"]
mod routing_refused;
use routing_refused::routing_refused;
#[path = "behaviors/drain.rs"]
mod drain;
pub use drain::drain;
#[path = "behaviors/drain_time_tier.rs"]
mod drain_time_tier;
use drain_time_tier::drain_time_tier;
#[path = "behaviors/drain_app_tier.rs"]
mod drain_app_tier;
use drain_app_tier::drain_app_tier;
#[path = "behaviors/drain_graph_tier.rs"]
mod drain_graph_tier;
use drain_graph_tier::drain_graph_tier;
#[path = "behaviors/context_for.rs"]
mod context_for;
pub use context_for::context_for;
#[path = "behaviors/member_of.rs"]
mod member_of;
use member_of::member_of;
#[path = "behaviors/scoped_reads.rs"]
mod scoped_reads;
use scoped_reads::scoped_reads;
#[path = "behaviors/journal_high_water.rs"]
mod journal_high_water;
use journal_high_water::journal_high_water;
#[path = "behaviors/report.rs"]
mod report;
use report::report;
