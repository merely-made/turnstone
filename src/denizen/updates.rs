//! Updates to installed scripts and components. An update keeps the participant's
//! node, subject, world and history, and changes its body, revision and generation.

use command_packs::{Judgement, Release, UpdatePolicy};

use super::*;

/// The installed participant a staged file is a newer release of.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateOf {
    pub member: Uuid,
    pub added: Vec<String>,
    /// Why it waits for the person, or `None` when it may apply.
    pub why: Option<String>,
}

/// What a participant was before its last update.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Previous {
    pub revision: String,
    pub component: bool,
    pub release: Option<Release>,
}

/// Everything a participant asks for, in the words the review shows.
pub fn asks(pending: &PendingInstall) -> Vec<String> {
    let rings = pending.rings.iter().map(|ring| ring.name().to_string());
    let wakes = pending.watch_url.iter().map(|url| format!("wakes on {url}"));
    rings.chain(wakes).collect()
}

/// Find the participant this staged file updates, and judge the update.
pub fn update_of(app: &App, pending: &PendingInstall) -> Option<UpdateOf> {
    let next = pending.release.as_ref()?;
    let (member, record, current) = app.denizens.residents.keys().find_map(|member| {
        let record = app.denizens.admissions.get(*member)?;
        let release = record.release.as_ref()?;
        release.same_line(next).then_some((*member, record, release))
    })?;
    let mut added = asks(pending);
    added.retain(|ask| !record.asks.contains(ask));
    // The person chose this file, so "never" still lets them confirm it.
    let policy = match app.packs.as_ref().map(|packs| packs.update_policy()) {
        Some(UpdatePolicy::Apply) => UpdatePolicy::Apply,
        _ => UpdatePolicy::Ask,
    };
    let why = match current.judge(next, &added, policy) {
        Judgement::Apply => None,
        Judgement::Ask(why) => Some(why),
        Judgement::Never => Some("updates are turned off".into()),
    };
    Some(UpdateOf { member, added, why })
}

fn kept_path(session_dir: &Path, revision: &BodyRevision) -> PathBuf {
    session_dir.join("denizens").join("kept").join(revision.0.to_hex())
}

/// Keep the body an update is about to replace.
pub(super) fn keep_previous(app: &App, member: Uuid) -> Result<Previous, String> {
    let record = app
        .denizens
        .admissions
        .get(member)
        .ok_or("the participant has no durable admission record")?;
    let revision = record.binding.revision;
    let facets = app.graph_runtimes.facets();
    let body = resident_body(facets, member, &app.session_dir())
        .filter(|body| revision.matches(body))
        .ok_or("the installed body changed or is unreadable")?;
    let target = kept_path(&app.session_dir(), &revision);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(target.parent().unwrap_or(&target))?;
        std::fs::write(&target, &body)
    };
    write().map_err(|error| format!("cannot keep the earlier version: {error}"))?;
    Ok(Previous {
        revision: crate::resident_admission::revision_text(&revision),
        component: facets.get(&member, &periplus::FacetId::new(COMPONENT_FACET)).is_some(),
        release: record.release.clone(),
    })
}

/// Return to the version the last update replaced.
pub fn go_back(app: &mut App, member: Uuid) -> Result<Uuid, String> {
    let previous = app
        .denizens
        .admissions
        .get(member)
        .and_then(|record| record.previous.clone())
        .ok_or("there is no earlier version")?;
    let label = app
        .denizens
        .residents
        .get(&member)
        .map(|resident| resident.label.clone())
        .ok_or("the participant is not installed")?;
    let revision = crate::resident_admission::parse_revision(&previous.revision)?;
    let path = kept_path(&app.session_dir(), &revision);
    let bytes = std::fs::read(&path).map_err(|error| format!("the earlier version: {error}"))?;
    if !revision.matches(&bytes) {
        return Err("the kept copy of the earlier version changed".into());
    }
    let mut pending = stage_body(&path, label, bytes, previous.component)?;
    pending.release = previous.release;
    pending.update_of = Some(UpdateOf {
        member,
        added: Vec::new(),
        why: None,
    });
    install(app, pending)
}
