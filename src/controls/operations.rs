//! Both hosts use the owner's data. Resolving a contract is only a
//! prerequisite to asking the current showing and owner for an offer.
use super::{
    subjects::Reading,
    workflows::{Op, Program},
    *,
};
use hest::{
    EffectClass,
    declarations::{
        Catalog, Declaration, Kind, Package, Provider, ProviderRule, Reference, Saved, Signature,
        Subject, Version,
    },
};
use std::sync::LazyLock;

pub const PUBLICATION: &str = include_str!("operations.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    owner: String,
    version: Version,
    schema: u16,
    context: String,
    input: String,
    output: String,
    placements: BTreeMap<String, Placement>,
    commands: BTreeMap<String, Command>,
    readings: BTreeMap<String, Observation>,
    notebook: BTreeMap<String, Notebook>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    native: String,
    browser: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command {
    label: String,
    meaning: String,
    subject: Option<String>,
    input: Option<String>,
    effect: EffectClass,
    #[serde(default)]
    destructive: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    label: String,
    meaning: String,
    value: String,
    unit: Option<String>,
    frame: String,
    updates: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notebook {
    pub label: String,
    pub short_label: Option<String>,
    pub meaning: String,
    pub role: String,
    pub input: String,
    pub output: String,
}

static SOURCE: LazyLock<Source> =
    LazyLock::new(|| toml::from_str(PUBLICATION).expect("owner inventory"));

pub fn notebook(id: &str) -> Option<&'static Notebook> {
    SOURCE.notebook.get(id)
}

fn subject(role: &str, kind: &str) -> Subject {
    Subject {
        role: role.into(),
        kind: kind.into(),
        min: 1,
        max: Some(1),
    }
}
fn reading_key(r: Reading) -> Option<&'static str> {
    match r {
        Reading::Label => None,
        Reading::Pane => Some("reading:pane"),
        Reading::Subject => Some("reading:subject"),
        Reading::Selection => Some("reading:selection"),
        Reading::Zoom => Some("reading:zoom"),
    }
}

struct Inventory {
    catalog: Catalog,
    legacy: BTreeMap<String, Reference>,
}

impl Inventory {
    fn load(browser: bool) -> Self {
        let mut legacy = BTreeMap::new();
        let mut declarations = Vec::new();
        let mut add = |id: &str, label: &str, meaning: &str, subjects: Vec<Subject>, kind: Kind| {
            // An explicit mapping belongs to Turnstone. A historical
            // placement key does not claim a foreign owner's namespace.
            let operation = Reference {
                id: format!("turnstone:{}", id.replace(':', ".")),
                version: SOURCE.version,
            };
            assert!(legacy.insert(id.to_owned(), operation.clone()).is_none());
            declarations.push(Declaration {
                operation,
                meaning: meaning.to_owned(),
                label: label.to_owned(),
                signature: Signature {
                    subjects,
                    kind,
                    wit: None,
                },
                accepts: Default::default(),
                retain_label: true,
            });
        };
        for (id, c) in &SOURCE.commands {
            add(
                id,
                &c.label,
                &c.meaning,
                vec![subject(
                    "source",
                    c.subject.as_deref().unwrap_or(&SOURCE.context),
                )],
                Kind::Command {
                    input: c.input.clone().unwrap_or_else(|| SOURCE.input.clone()),
                    result: Some(SOURCE.output.clone()),
                    effect: c.effect,
                    destructive: c.destructive,
                },
            );
        }
        for (id, n) in &SOURCE.notebook {
            add(
                id,
                &n.label,
                &n.meaning,
                vec![
                    subject("source", "passage/v1"),
                    subject("destination", "knot.note/v1"),
                ],
                Kind::Command {
                    input: n.input.clone(),
                    result: Some(n.output.clone()),
                    effect: EffectClass::DomainTruth,
                    destructive: false,
                },
            );
        }
        for r in [
            Reading::Pane,
            Reading::Subject,
            Reading::Selection,
            Reading::Zoom,
        ] {
            let id = reading_key(r).unwrap();
            let row = &SOURCE.readings[id];
            add(
                id,
                &row.label,
                &row.meaning,
                vec![subject("source", "showing/v1")],
                Kind::Reading {
                    value: row.value.clone(),
                    unit: row.unit.clone(),
                    frame: Some(row.frame.clone()),
                    updates: row.updates.clone(),
                },
            );
        }
        let mut catalog = Catalog::default();
        for d in &declarations {
            assert!(d.operation.namespace() == Some("turnstone"));
        }
        let pkg = Package {
            owner: SOURCE.owner.clone(),
            schema: SOURCE.schema,
            declarations,
        };
        catalog
            .publish(pkg, "turnstone", "turnstone", |s| {
                s.wit.is_none()
                    && match &s.kind {
                        Kind::Reading { value, .. } => {
                            matches!(value.as_str(), "count/v1" | "text/v1")
                        },
                        Kind::Command { input, result, .. } => matches!(
                            (input.as_str(), result.as_deref()),
                            ("turnstone.no-arguments/v1" | "turnstone.page-zoom-percent/v1", Some("turnstone.status/v1"))
                                | ("knot.clip.insert/v2", Some("knot.clip.receipt"))
                                | ("knot.clip-and-link/1", Some("knot.clip-and-link.results"))
                        ),
                    }
            })
            .expect("valid local contract");
        // Publish both meanings. Bind the historical local placement only
        // to this host's implementation, never the other host's provider.
        for (id, names) in &SOURCE.placements {
            let native = legacy.remove(&names.native).expect("native declaration");
            let web = legacy.remove(&names.browser).expect("browser declaration");
            assert!(
                legacy
                    .insert(id.clone(), if browser { web } else { native })
                    .is_none()
            );
        }
        // The built-in adapter's identity is stable. Actual availability,
        // grants and gesture witnesses are checked by the dispatchers.
        for operation in legacy.values() {
            let signature = catalog.inspect(operation).unwrap().signature.clone();
            catalog
                .implement(Provider {
                    operation: operation.clone(),
                    signature,
                    implementation: Version::FIRST,
                    key: SOURCE.owner.clone(),
                    generation: 1,
                })
                .expect("built-in adapter");
        }
        Inventory { catalog, legacy }
    }
}

static INVENTORY: LazyLock<Inventory> =
    LazyLock::new(|| Inventory::load(cfg!(target_arch = "wasm32")));

pub(super) fn needs_contract(id: &str) -> bool {
    SOURCE.placements.contains_key(id)
}

/// Inspect an operation without building a menu or starting the owner.
pub fn definition(id: &str) -> Option<&'static Declaration> {
    INVENTORY.catalog.inspect(INVENTORY.legacy.get(id)?)
}

/// A live claim to a built-in operation must also carry the declared
/// effect and confirmation requirements. Other owners have their own admission.
pub fn accepts_offer(id: &str, effect: EffectClass, destructive: bool) -> bool {
    let Some(d) = definition(id) else { return true };
    matches!(&d.signature.kind, Kind::Command {
        effect: declared, destructive: confirm, ..
    } if *declared == effect && *confirm == destructive)
}

fn step_keys(programs: &[Program]) -> impl Iterator<Item = &str> {
    programs
        .iter()
        .flat_map(|p| &p.steps)
        .filter_map(|step| match &step.op {
            Op::Command(id) => Some(id.as_str()),
            Op::Reading(r) => reading_key(*r),
            _ => None,
        })
}

/// A review belongs to one revision of the surface library. Local usage
/// names are for the editor only; they never enter a portable copy.
#[derive(PartialEq, Eq, Debug)]
pub struct Review {
    pub id: String,
    pub previous: Saved,
    pub proposed: Saved,
    pub uses: Vec<String>,
    revision: u64,
}

impl Library {
    pub fn has_unavailable_operations(&self) -> bool {
        self.operations
            .keys()
            .any(|id| self.check_operation(id).is_err())
    }

    pub fn explain_unavailable(&self, id: &str) -> Option<String> {
        let saved = self.operations.get(id)?;
        self.check_operation(id).err()?;
        Some(match &saved.explanation {
            Some(label) => format!("Unavailable: {label}"),
            None => "Unavailable operation".to_string(),
        })
    }

    /// A repair is a separate edit, never part of restoration or dispatch.
    pub fn review_operation(&self, id: &str, provider: ProviderRule) -> Result<Review, String> {
        let key = INVENTORY
            .legacy
            .get(id)
            .ok_or("Owner declaration unavailable")?;
        let previous = self
            .operations
            .get(id)
            .ok_or("Saved operation unavailable")?
            .clone();
        let proposed = INVENTORY
            .catalog
            .save(key, provider, true)
            .map_err(|e| format!("{e:?}"))?;
        INVENTORY
            .catalog
            .resolve(&proposed, &SOURCE.owner)
            .map_err(|e| format!("{e:?}"))?;
        let mut uses = Vec::new();
        for group in self.definitions.values() {
            for face in &group.members {
                if face.binding.actions().contains(&id)
                    || self
                        .targets
                        .get(&face.key)
                        .and_then(|t| reading_key(t.reading))
                        == Some(id)
                {
                    uses.push(format!("{} / {} ({})", group.name, face.label, face.key));
                }
            }
        }
        for (name, binding) in [
            ("Back", &self.compass.back),
            ("Forward", &self.compass.forward),
        ] {
            if binding.actions().contains(&id) {
                uses.push(format!("Compass: {name}"));
            }
        }
        for query in self
            .queries
            .iter()
            .chain(self.pane_queries.values().flatten())
        {
            if query.pins.iter().any(|pin| pin == id) || query.excluded.contains(id) {
                uses.push(format!("Query: {} ({})", query.name, query.id));
            }
        }
        for p in &self.workflows {
            if step_keys(std::slice::from_ref(p)).any(|v| v == id) {
                uses.push(format!("Workflow: {} ({})", p.name, p.id));
            }
        }
        Ok(Review {
            id: id.into(),
            previous,
            proposed,
            uses,
            revision: self.revision,
        })
    }

    /// Apply only to a draft. The normal editor still validates the entire
    /// library and performs its revision-checked save.
    pub fn accept_review(&mut self, review: Review) -> Result<(), String> {
        if review != self.review_operation(&review.id, review.proposed.provider.clone())? {
            return Err("Operation or uses changed. Review again.".into());
        }
        if review.previous.signature != review.proposed.signature {
            return Err("Contract changed. Edit the affected bindings and inputs.".into());
        }
        self.operations.insert(review.id, review.proposed);
        Ok(())
    }

    pub fn restore_operations(&mut self) {
        let keys = self
            .definitions
            .values()
            .flat_map(|g| &g.members)
            .flat_map(|f| f.binding.actions())
            .chain(self.compass.back.actions())
            .chain(self.compass.forward.actions())
            .chain(self.targets.values().filter_map(|t| reading_key(t.reading)))
            .chain(step_keys(&self.workflows))
            .chain(
                self.queries
                    .iter()
                    .chain(self.pane_queries.values().flatten())
                    .flat_map(|q| q.pins.iter().chain(&q.excluded))
                    .map(String::as_str),
            )
            .filter(|s| !s.is_empty())
            .collect::<BTreeSet<_>>();
        self.operations.retain(|id, _| keys.contains(id.as_str()));
        for id in keys {
            if let Some(saved) = self.operations.get_mut(id) {
                INVENTORY.catalog.redact(
                    saved,
                    INVENTORY
                        .legacy
                        .get(id)
                        .is_some_and(|key| key.id == saved.operation.id),
                );
            } else if let Some(key) = INVENTORY.legacy.get(id)
                && let Ok(saved) = INVENTORY.catalog.save(key, ProviderRule::Follow, true)
            {
                self.operations.insert(id.into(), saved);
            }
        }
    }

    /// Absence is not a match. Program, pack and generated pane tokens
    /// have independent resolvers; never manufacture a saved claim for them.
    pub fn check_operation(&self, id: &str) -> Result<(), String> {
        let Some(saved) = self.operations.get(id) else {
            return Ok(());
        };
        let expected = INVENTORY
            .legacy
            .get(id)
            .ok_or_else(|| format!("Unavailable operation: {id}"))?;
        if expected.id != saved.operation.id {
            return Err(format!("Changed operation: {id}"));
        }
        INVENTORY
            .catalog
            .resolve(saved, &SOURCE.owner)
            .map(|_| ())
            .map_err(|e| format!("Review {id}: {e:?}"))
    }

    pub(super) fn check_reading(&self, r: Reading) -> Result<(), String> {
        if let Some(id) = reading_key(r) {
            self.check_operation(id)?
        }
        Ok(())
    }

    pub(super) fn export_contracts(
        &self,
        commands: &BTreeSet<String>,
        programs: &[Program],
    ) -> Result<BTreeMap<String, Saved>, String> {
        let mut out = BTreeMap::new();
        for id in commands
            .iter()
            .map(String::as_str)
            .chain(step_keys(programs))
        {
            self.check_operation(id)?;
            if let Some(key) = INVENTORY.legacy.get(id) {
                let mut saved = match self.operations.get(id) {
                    Some(saved) => saved.clone(),
                    None => INVENTORY
                        .catalog
                        .save(key, ProviderRule::Follow, false)
                        .map_err(|e| format!("{id}: {e:?}"))?,
                };
                saved.explanation = None;
                saved.provider = ProviderRule::Follow;
                out.insert(id.to_owned(), saved);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "operations/tests.rs"]
mod tests;
