use super::{Activation, Application, RESOLVE, kind, next_id};
use incipit::application::{Contract, Definition, Inventory, Offer, Prepared, Refusal};
use std::fmt::Write;
use std::sync::{Arc, atomic::AtomicBool};

pub struct Selection {
    definition: Definition,
    inventory: Inventory,
}

impl Selection {
    pub fn host(source: &str) -> Result<Self, Refusal> {
        use crate::panes::PaneRenderer;

        let panes = crate::panes::BUILTIN_PANES.iter().filter_map(|pane| {
            let supported = match pane.renderer {
                PaneRenderer::Graph
                | PaneRenderer::Workbench
                | PaneRenderer::Inspector
                | PaneRenderer::Roster
                | PaneRenderer::Overmap
                | PaneRenderer::Arrange => true,
                #[cfg(not(target_arch = "wasm32"))]
                PaneRenderer::Comms | PaneRenderer::Trail | PaneRenderer::Settings => true,
                _ => false,
            };
            supported.then_some(pane.id.as_ref())
        });
        Self::new(source, panes)
    }

    pub(super) fn new<'a>(
        source: &str,
        panes: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Refusal> {
        let definition = Definition::read(source)?;
        let generation = next_id()?;
        let offer = |input: &str, output: &str| Offer {
            contract: Contract {
                version: 1,
                input: input.into(),
                output: output.into(),
            },
            generation,
        };
        let mut inventory: Inventory = panes
            .into_iter()
            .map(|id| (id.to_owned(), offer("context", "pane")))
            .collect();
        inventory.insert(RESOLVE.into(), offer("location", "destination"));
        Ok(Self {
            definition,
            inventory,
        })
    }

    fn check(&self, name: &str) -> Result<(Prepared, bool, super::workspace::Placement), Refusal> {
        let entry = self.definition.prepare(name, &self.inventory)?;
        let workspace = entry.workspace();
        if !matches!(workspace.root.as_str(), kind::GRAPH | kind::WORKBENCH) {
            return Err(Refusal::Incompatible(workspace.root.clone()));
        }
        if workspace.tools.iter().any(|role| role == RESOLVE) {
            return Err(Refusal::Incompatible(RESOLVE.into()));
        }
        let request = &self.definition.entries[name];
        if request.input != "location" || request.output != "destination" {
            return Err(Refusal::Incompatible(name.into()));
        }
        let activity_rail = workspace
            .settings
            .get("activity_rail")
            .and_then(|value| value.parse::<bool>().ok())
            .ok_or_else(|| Refusal::Invalid("activity_rail".into()))?;
        let placement = super::workspace::Placement::parse(&workspace.settings)?;
        Ok((entry, activity_rail, placement))
    }

    pub fn inspect(&self, selected: &str) -> String {
        let definition = &self.definition;
        let mut report = format!(
            "Application {} revision {}\nSelected entry: {selected}\nDeclared roles:\n",
            definition.id, definition.revision
        );
        for (id, contract) in &definition.roles {
            let _ = writeln!(
                report,
                "  {id} v{}: {} -> {}",
                contract.version, contract.input, contract.output
            );
        }
        report.push_str("Resolved roles:\n");
        for (id, contract) in &definition.roles {
            match self.inventory.get(id) {
                Some(offer) if &offer.contract == contract => {
                    let _ = writeln!(
                        report,
                        "  {id}: available (generation {})",
                        offer.generation
                    );
                },
                Some(_) => {
                    let _ = writeln!(report, "  {id}: incompatible contract");
                },
                None => {
                    let _ = writeln!(report, "  {id}: unavailable");
                },
            }
        }
        report.push_str("Entries:\n");
        for (name, entry) in &definition.entries {
            let workspace = &definition.workspaces[&entry.workspace];
            let _ = writeln!(
                report,
                "  {name}: workspace {}, root {}, steps [{}], tools [{}]",
                entry.workspace,
                workspace.root,
                entry.steps.join(", "),
                workspace.tools.join(", ")
            );
            match self.check(name) {
                Ok((prepared, rail, placement)) => {
                    let _ = writeln!(report, "    ready, activity_rail={rail}");
                    let _ = writeln!(report, "    {}", placement.describe());
                    for error in prepared.missing_tools() {
                        let _ = writeln!(report, "    optional tool: {error}");
                    }
                },
                Err(error) => {
                    let _ = writeln!(report, "    blocked: {error}");
                },
            }
        }
        if !definition.entries.contains_key(selected) {
            let _ = writeln!(report, "  {selected}: unknown entry");
        }
        report
    }

    pub fn prepare(self, name: &str) -> Result<Application, Refusal> {
        let (entry, activity_rail, placement) = self.check(name)?;
        Ok(Application {
            sizing: None,
            activation: Arc::new(Activation {
                id: self.definition.id,
                revision: self.definition.revision,
                entry_name: name.to_owned(),
                workspace: self.definition.entries[name].workspace.clone(),
                inventory: self.inventory,
                entry,
                placement,
                started: AtomicBool::new(false),
            }),
            activity_rail,
        })
    }
}
