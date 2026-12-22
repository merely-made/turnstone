use command_packs::CommandContext;

use super::{App, palette::CONTEXT_COMMANDS};
use crate::action::{Action, Effect};
use crate::command_packs::{APP_TARGET, Level, PACK_CATEGORY};
use crate::observe::AppEvent;

fn level(dev: bool) -> Level {
    if dev { Level::Dev } else { Level::Conformant }
}

impl App {
    pub(crate) fn pack_rows(&self) -> Vec<(String, Action)> {
        let Some(packs) = &self.packs else {
            return Vec::new();
        };
        packs
            .commands_for(APP_TARGET)
            .into_iter()
            .map(|command| {
                let id = command.id;
                (command.label, Action::RunPackCommand { id })
            })
            .collect()
    }

    pub(crate) fn pack_command(&self, id: &str) -> Option<cambium::Command> {
        let mut command = self
            .packs
            .as_ref()?
            .commands_for(APP_TARGET)
            .into_iter()
            .find(|command| command.id == id)?;
        command.category = PACK_CATEGORY.into();
        Some(command)
    }

    fn pack_context(&self) -> CommandContext {
        let observed = self.command_observation();
        let mut context = CommandContext::new();
        if let Some(member) = observed.member {
            context = context.with_selection([member.to_string()]);
        }
        if let Some(graph) = observed.graph {
            context = context.with_focus("graph", Some(format!("{graph:?}")));
        }
        context
    }

    pub(crate) fn pack_status_lines(&self) -> Vec<String> {
        self.packs.iter().flat_map(|packs| packs.status_lines())
            .chain(self.mods.iter().flat_map(|mods| mods.status_lines())
                .filter(|line| !line.starts_with("No mod project")))
            .collect()
    }

    pub(super) fn open_pack_status(&mut self) -> Vec<Effect> {
        self.summon_pane(crate::panes::PaneKindId::new(crate::panes::kind::SETTINGS))
    }

    pub(super) fn run_pack_command(&mut self, id: String) -> Vec<Effect> {
        let Some(packs) = self.packs.clone() else {
            return vec![Effect::Redraw];
        };
        packs.offer(&self.command_catalog().set);
        let invocations = match packs.run(&id, &self.pack_context()) {
            Ok(invocations) => invocations,
            Err(reason) => {
                self.events.push(AppEvent::PackRefused(reason));
                return self.open_pack_status();
            },
        };
        let mut effects = Vec::new();
        for invocation in &invocations {
            let catalog = self.command_catalog();
            let refusal = match catalog.set.get(&invocation.id) {
                None => Some("is no longer offered".to_string()),
                Some(command) if command.category == CONTEXT_COMMANDS => {
                    Some("is a context row, not a command".to_string())
                },
                Some(command) if command.category == PACK_CATEGORY => {
                    Some("is a pack command; packs do not run packs".to_string())
                },
                Some(command) => command.disabled_reason.clone(),
            };
            let action = catalog.action(&invocation.id).cloned();
            match (refusal, action) {
                (None, Some(action)) => effects.extend(self.update(action)),
                (reason, _) => {
                    let line = format!(
                        "{id} refused: request {} {}",
                        invocation.id,
                        reason.unwrap_or_else(|| "has no action".into())
                    );
                    packs.note_refusal(line.clone());
                    self.events.push(AppEvent::PackRefused(line));
                    effects.extend(self.open_pack_status());
                    return effects;
                },
            }
        }
        self.events.push(AppEvent::PackRan {
            id,
            requests: invocations.len(),
        });
        effects.push(Effect::Redraw);
        effects
    }

    fn pack_outcome(&mut self, result: Result<(), String>) -> Vec<Effect> {
        if let Err(reason) = result {
            self.events.push(AppEvent::PackRefused(reason));
        }
        self.recompute_omnibar_suggestions();
        vec![Effect::Redraw]
    }

    pub(super) fn install_command_pack(&mut self, path: String, dev: bool) -> Vec<Effect> {
        let result = self.packs.as_ref().map(|packs| {
            packs
                .install(std::path::Path::new(&path), level(dev))
                .map(drop)
        });
        self.pack_outcome(result.unwrap_or(Ok(())))
    }

    pub(super) fn reload_command_pack(&mut self, id: String) -> Vec<Effect> {
        let result = self.packs.as_ref().map(|packs| packs.reload(&id));
        self.pack_outcome(result.unwrap_or(Ok(())))
    }

    pub(super) fn unload_command_pack(&mut self, id: String) -> Vec<Effect> {
        let result = self.packs.as_ref().map(|packs| packs.unload(&id));
        self.pack_outcome(result.unwrap_or(Ok(())))
    }

    pub(super) fn set_command_pack_level(&mut self, id: String, dev: bool) -> Vec<Effect> {
        let result = self
            .packs
            .as_ref()
            .map(|packs| packs.set_level(&id, level(dev)));
        self.pack_outcome(result.unwrap_or(Ok(())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_packs::tests::copy_fixture;

    fn app_with_pack() -> (App, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let root = copy_fixture(dir.path());
        let mut app = App::test_stub();
        let host = crate::command_packs::open(dir.path());
        host.install(&root, Level::Conformant).unwrap();
        app.packs = Some(std::sync::Arc::new(host));
        (app, dir)
    }

    #[test]
    fn pack_commands_join_the_catalog_under_their_own_ids() {
        let (app, _dir) = app_with_pack();
        assert!(
            app.available_actions()
                .iter()
                .any(|(label, _)| label == "Demo: fit the view")
        );
        let catalog = app.command_catalog();
        let command = catalog.set.get("demo-pack:fit").unwrap();
        assert_eq!(command.category, PACK_CATEGORY);
        assert_eq!(catalog.id_of("Demo: fit the view"), Some("demo-pack:fit"));
        assert!(catalog.set.get(cambium::catalogue::ids::VIEW_FIT).is_some());
    }

    #[test]
    fn a_pack_command_labelled_like_a_host_command_keeps_its_own_row() {
        let dir = tempfile::tempdir().unwrap();
        let root = copy_fixture(dir.path());
        let manifest = root.join("mod.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(
            &manifest,
            text.replace("Demo: fit the view", "Fit to view")
                .replace("Demo: reload the page", "Reseed layout"),
        )
        .unwrap();
        let mut app = App::test_stub();
        let host = crate::command_packs::open(dir.path());
        host.install(&root, Level::Conformant).unwrap();
        app.packs = Some(std::sync::Arc::new(host));

        let catalog = app.command_catalog();
        for (label, host, pack) in [
            ("Fit to view", cambium::catalogue::ids::VIEW_FIT, "demo-pack:fit"),
            ("Reseed layout", "Reseed layout", "demo-pack:reload"),
        ] {
            assert_eq!(catalog.id_of(label), Some(host));
            assert_eq!(catalog.set.get(host).unwrap().label, label);
            let qualified = format!("{label} \u{00b7} {pack}");
            assert_eq!(catalog.id_of(&qualified), Some(pack));
            assert_eq!(catalog.set.get(pack).unwrap().label, qualified);
            assert_eq!(
                catalog.action(pack),
                Some(&Action::RunPackCommand { id: pack.into() })
            );
        }

        app.update(Action::OmnibarOpen { command: true });
        app.update(Action::OmnibarInsert("fit to view".into()));
        let row = app
            .omnibar
            .suggestions
            .iter()
            .position(|row| {
                matches!(row, crate::ui::Suggestion::Act { action, .. }
                    if *action == Action::RunPackCommand { id: "demo-pack:fit".into() })
            })
            .expect("the pack command is found by its label");
        app.update(Action::OmnibarToggleKeepRow(row));
        assert_eq!(app.command_choices.added, ["demo-pack:fit"]);
        assert!(app.command_choices.removed.is_empty());
        app.update(Action::OmnibarCommitRow(row));
        assert!(app.events.iter().any(
            |event| matches!(event, AppEvent::PackRan { id, .. } if id == "demo-pack:fit")
        ));
    }

    #[test]
    fn a_granted_run_dispatches_and_a_refused_one_shows_its_reason() {
        let (mut app, _dir) = app_with_pack();
        app.update(Action::RunPackCommand {
            id: "demo-pack:fit".into(),
        });
        assert!(app.events.iter().any(|e| matches!(e, AppEvent::PackRan { requests: 1, .. })));
        app.update(Action::RunPackCommand {
            id: "demo-pack:reload".into(),
        });
        assert!(!app.omnibar.open);
        assert!(app.active_pane.and_then(|id| app.pane_content(id)).is_some_and(|pane| pane.kind_id().as_str() == crate::panes::kind::SETTINGS));
        let rows = app.pack_status_lines().join("\n");
        assert!(rows.contains("not granted nav:reload"), "{rows}");
    }
}
