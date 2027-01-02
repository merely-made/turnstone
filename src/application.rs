pub mod kind;
mod selection;
mod workspace;

use incipit::application::{Inventory, Outcome, Payload, Prepared, Refusal};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

pub use selection::Selection;
pub use workspace::{OverviewLimits, Saving, SourceView};

pub const STOCK: &str = include_str!("../application/turnstone.toml");
pub const DEFAULT_ENTRY: &str = "start";
const RESOLVE: &str = "turnstone.resolve";

fn next_id() -> Result<u64, Refusal> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map_err(|_| Refusal::Invalid("application identity exhausted".into()))
}

#[derive(Clone)]
pub struct Application {
    activation: Arc<Activation>,
    sizing: Option<Arc<crate::panes::minimums::Sizing>>,
    pub activity_rail: bool,
}

struct Activation {
    id: String,
    revision: u64,
    entry_name: String,
    workspace: String,
    inventory: Inventory,
    entry: Prepared,
    placement: workspace::Placement,
    started: AtomicBool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Resume,
    Address(String),
    Search(String),
}

enum Value {
    Location(String),
    Destination(Destination),
}

impl Payload for Value {
    fn kind(&self) -> &str {
        match self {
            Self::Location(_) => "location",
            Self::Destination(_) => "destination",
        }
    }
}

impl Application {
    pub fn stock() -> Result<Self, Refusal> {
        Selection::host(STOCK)?.prepare(DEFAULT_ENTRY)
    }

    pub fn load<'a>(
        source: &str,
        panes: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Refusal> {
        Selection::new(source, panes)?.prepare(DEFAULT_ENTRY)
    }

    pub fn id(&self) -> &str {
        &self.activation.id
    }

    pub fn revision(&self) -> u64 {
        self.activation.revision
    }

    pub fn entry_name(&self) -> &str {
        &self.activation.entry_name
    }

    pub fn workspace(&self) -> &str {
        &self.activation.workspace
    }

    pub fn root(&self) -> &str {
        &self.activation.entry.workspace().root
    }

    pub fn available(&self, id: &str) -> bool {
        #[cfg(target_arch = "wasm32")]
        if id == crate::controls::places::DIAL {
            return self.available(crate::panes::kind::WORKBENCH)
                && self.available(crate::panes::kind::SETTINGS);
        }
        if crate::controls::places::Role::parse(id).is_some() {
            // Use the entry directly: tools() itself calls available().
            let entry = &self.activation.entry;
            let settings = crate::panes::kind::SETTINGS;
            return entry.available(settings)
                && (self.root() == settings
                    || entry.workspace().tools.iter().any(|k| k == settings));
        }
        self.activation.entry.available(id)
    }

    pub fn tools(&self) -> impl Iterator<Item = &str> {
        self.activation
            .entry
            .workspace()
            .tools
            .iter()
            .filter(|id| self.available(id))
            .map(String::as_str)
    }

    pub fn missing_tools(&self) -> &[Refusal] {
        self.activation.entry.missing_tools()
    }

    pub fn launch(&self, input: &str) -> Result<Destination, Refusal> {
        if self.activation.started.swap(true, Ordering::AcqRel) {
            return Err(Refusal::Finished);
        }
        self.resolve(input)
    }

    fn begin(&self, input: &str) -> Result<incipit::application::Run<Value>, Refusal> {
        let value = Value::Location(input.trim().to_owned());
        self.activation
            .entry
            .clone()
            .start(&self.activation.inventory, next_id()?, value)
    }

    pub fn resolve(&self, input: &str) -> Result<Destination, Refusal> {
        let mut run = self.begin(input)?;
        while let Some(request) = run.dispatch(&self.activation.inventory)? {
            let destination = match (request.ticket.role.as_str(), request.input) {
                (RESOLVE, Value::Location(text)) if text.is_empty() => Destination::Resume,
                (RESOLVE, Value::Location(text)) => {
                    match crate::browser::normalize_address(&text) {
                        Some(address) => Destination::Address(address),
                        None => Destination::Search(text),
                    }
                },
                (role, _) => return Err(Refusal::Incompatible(role.into())),
            };
            run.complete(
                &self.activation.inventory,
                request.ticket,
                Outcome::Completed(Value::Destination(destination)),
            )?;
        }
        match run.outcome() {
            Some(Outcome::Completed(Value::Destination(value))) => Ok(value.clone()),
            _ => Err(Refusal::UnexpectedCompletion),
        }
    }
}

#[cfg(test)]
mod tests;
