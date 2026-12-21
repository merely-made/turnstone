pub mod kind;

use incipit::application::{
    Contract, Definition, Inventory, Offer, Outcome, Payload, Prepared, Refusal,
};
use std::sync::OnceLock;

pub const STOCK: &str = include_str!("../application/turnstone.toml");
const RESOLVE: &str = "turnstone.resolve";

pub struct Application {
    inventory: Inventory,
    entry: Prepared,
    pub activity_rail: bool,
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

fn offer(input: &str, output: &str) -> Offer {
    Offer {
        contract: Contract {
            version: 1,
            input: input.into(),
            output: output.into(),
        },
        generation: 1,
    }
}

impl Application {
    pub fn load<'a>(
        source: &str,
        panes: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Refusal> {
        let definition = Definition::read(source)?;
        if definition.id != "turnstone" {
            return Err(Refusal::Invalid(definition.id));
        }
        let mut inventory: Inventory = panes
            .into_iter()
            .map(|id| (id.to_owned(), offer("context", "pane")))
            .collect();
        inventory.insert(RESOLVE.into(), offer("location", "destination"));
        let entry = definition.prepare("start", &inventory)?;
        let workspace = entry.workspace();
        if workspace.root != kind::GRAPH {
            return Err(Refusal::Incompatible(workspace.root.clone()));
        }
        let activity_rail = workspace
            .settings
            .get("activity_rail")
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| Refusal::Invalid("activity_rail".into()))?;
        Ok(Self {
            inventory,
            entry,
            activity_rail,
        })
    }

    pub fn tools(&self) -> impl Iterator<Item = &str> {
        self.entry
            .workspace()
            .tools
            .iter()
            .filter(|id| self.entry.available(id))
            .map(String::as_str)
    }

    pub fn missing_tools(&self) -> &[Refusal] {
        self.entry.missing_tools()
    }

    pub fn resolve(&self, input: &str) -> Result<Destination, Refusal> {
        let value = Value::Location(input.trim().to_owned());
        let mut run = self.entry.clone().start(&self.inventory, 0, value)?;
        while let Some(request) = run.dispatch(&self.inventory)? {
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
                &self.inventory,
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

pub fn installed() -> Result<&'static Application, &'static Refusal> {
    static APP: OnceLock<Result<Application, Refusal>> = OnceLock::new();
    APP.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        let panes = crate::panes::BUILTIN_PANES
            .iter()
            .map(|pane| pane.id.as_ref());
        #[cfg(target_arch = "wasm32")]
        let panes = [kind::GRAPH];
        Application::load(STOCK, panes)
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_and_location_use_the_same_project() {
        let app = installed().unwrap();
        assert!(app.activity_rail);
        assert_eq!(app.resolve(" ").unwrap(), Destination::Resume);
        assert_eq!(
            app.resolve(" mer3ly.net ").unwrap(),
            Destination::Address("https://mer3ly.net".into())
        );
        assert_eq!(
            app.resolve("a local search").unwrap(),
            Destination::Search("a local search".into())
        );
        assert_eq!(
            app.resolve("gemini://foo").unwrap(),
            Destination::Address("gemini://foo".into())
        );
    }

    #[test]
    fn admission_reports_unavailable_tools_and_preserves_order() {
        let app = Application::load(STOCK, [kind::TRAIL, kind::GRAPH, kind::ARRANGE]).unwrap();
        assert_eq!(
            app.tools().collect::<Vec<_>>(),
            [kind::ARRANGE, kind::TRAIL]
        );
        assert_eq!(app.missing_tools().len(), 4);
        assert!(matches!(
            Application::load(STOCK, []),
            Err(Refusal::Missing(_))
        ));
        assert!(Application::load(&STOCK.replace("true", "sometimes"), [kind::GRAPH]).is_err());
    }
}
