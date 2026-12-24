use std::collections::HashMap;
use std::path::{Path, PathBuf};

use periplus::{Container, GraphLog, Relation};
use identity::IdentityProvider;
use insigne::delegation::SignedDelegationCertificate;
use muniment::{Journal, LogId};
use servitor::delegation::{DelegationTable, root_certificates};
use servitor::resident::{BodyRevision, Lifecycle, ResidentBinding};
use servitor::{Cap, Gate, Grant, Mode, Subject};
use uuid::Uuid;

use crate::app::App;

pub const SCENARIO_SOURCE_FACET: &str = "scenario.source";

pub const COMPONENT_FACET: &str = "component.file";

pub const SCENARIO_SCOPE: &str = "scenario/";

pub const RUN_BUDGET: u64 = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub enum PackBody {
    Scenario(String),
    Component(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingInstall {
    pub path: PathBuf,
    pub label: String,
    pub body: PackBody,
    pub subject: Subject,
    pub rings: Vec<crate::ring::Ring>,
    pub watch_url: Option<String>,
    pub deadband: Option<servitor::Deadband>,
    /// Who signed it and as which version.
    pub release: Option<command_packs::Release>,
    pub signature_problem: Option<String>,
    pub update_of: Option<UpdateOf>,
}

pub struct Resident {
    pub subject: Subject,
    pub label: String,
    pub nested: GraphLog<Container, Relation>,
    pub binding: ResidentBinding,
}

#[derive(Default)]
pub struct Denizens {
    pub residents: HashMap<Uuid, Resident>,
    pub authority: DelegationTable,
    pub gate: Gate,
    pub admissions: crate::resident_admission::ResidentAdmissions,
    pub admission_error: Option<String>,
}

pub const PENDING_IDENTITY: &str = crate::identity::PENDING;

#[cfg(test)]
#[path = "denizen/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "denizen/update_tests.rs"]
mod update_tests;

#[path = "denizen/read_cap.rs"]
mod read_cap;
pub use read_cap::read_cap;
#[path = "denizen/world_cap.rs"]
mod world_cap;
pub use world_cap::world_cap;
#[path = "denizen/denizen_facets.rs"]
pub mod denizen_facets;
#[path = "denizen/pack_body_kind.rs"]
mod pack_body_kind;
#[path = "denizen/parse_watch.rs"]
mod parse_watch;
pub use parse_watch::parse_watch;
#[path = "denizen/parse_deadband.rs"]
mod parse_deadband;
pub use parse_deadband::parse_deadband;
#[path = "denizen/default_rings.rs"]
mod default_rings;
pub use default_rings::default_rings;
#[path = "denizen/denizens_new.rs"]
mod denizens_new;
#[path = "denizen/stage_install.rs"]
mod stage_install;
pub use stage_install::stage_install;
use stage_install::stage_body;
#[path = "denizen/updates.rs"]
mod updates;
pub use updates::{Previous, UpdateOf, asks, go_back, update_of};
#[path = "denizen/component_path.rs"]
mod component_path;
pub use component_path::component_path;
#[path = "denizen/review_line.rs"]
mod review_line;
pub use review_line::review_line;
#[path = "denizen/denizen_url.rs"]
mod denizen_url;
pub use denizen_url::denizen_url;
#[path = "denizen/nested_log_path.rs"]
mod nested_log_path;
pub use nested_log_path::nested_log_path;
#[path = "denizen/archived_world_path.rs"]
mod archived_world_path;
pub use archived_world_path::archived_world_path;
#[path = "denizen/archive_world.rs"]
mod archive_world;
pub use archive_world::archive_world;
#[path = "denizen/unarchive_world.rs"]
mod unarchive_world;
pub use unarchive_world::unarchive_world;
#[path = "denizen/purge_archived_world.rs"]
mod purge_archived_world;
pub use purge_archived_world::purge_archived_world;
#[path = "denizen/save_nested.rs"]
mod save_nested;
pub use save_nested::save_nested;
#[path = "denizen/load_nested.rs"]
mod load_nested;
pub use load_nested::load_nested;
#[path = "denizen/rebuild.rs"]
mod rebuild;
pub use rebuild::rebuild;
#[path = "denizen/resident_body.rs"]
mod resident_body;
use resident_body::resident_body;
#[path = "denizen/hex_to_bytes.rs"]
mod hex_to_bytes;
use hex_to_bytes::hex_to_bytes;
#[path = "denizen/watches_path.rs"]
mod watches_path;
pub use watches_path::watches_path;
#[path = "denizen/save_watches.rs"]
mod save_watches;
pub use save_watches::save_watches;
#[path = "denizen/load_watches.rs"]
mod load_watches;
pub use load_watches::load_watches;
#[path = "denizen/certs_path.rs"]
mod certs_path;
pub use certs_path::certs_path;
#[path = "denizen/load_certs.rs"]
mod load_certs;
pub use load_certs::load_certs;
#[path = "denizen/residency_resource.rs"]
mod residency_resource;
pub use residency_resource::residency_resource;
#[path = "denizen/cert_nonce.rs"]
mod cert_nonce;
use cert_nonce::cert_nonce;
#[path = "denizen/now_ms.rs"]
mod now_ms;
pub use now_ms::now_ms;
#[cfg(test)]
#[path = "denizen/issue_install_certificates.rs"]
mod issue_install_certificates;
#[cfg(test)]
pub use issue_install_certificates::issue_install_certificates;
#[path = "denizen/save_certs_strict.rs"]
mod save_certs_strict;
use save_certs_strict::save_certs_strict;
#[path = "denizen/issue_install_certificates_for_generation.rs"]
mod issue_install_certificates_for_generation;
pub use issue_install_certificates_for_generation::issue_install_certificates_for_generation;
#[path = "denizen/install_caps.rs"]
mod install_caps;
pub use install_caps::install_caps;
#[path = "denizen/install.rs"]
mod install;
pub use install::install;
