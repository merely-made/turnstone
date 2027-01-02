use command_packs::{CommandContext, RunOutcome};

use super::{App, palette::CONTEXT_COMMANDS};
use crate::action::{Action, Effect};
use crate::command_packs::{APP_TARGET, Level, PACK_CATEGORY};
use crate::observe::AppEvent;
use crate::controls::{page_zoom, scripts::Script};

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
        let mut offered = self.command_catalog().set;
        if self.surface_action("page:zoom-reset").is_some() {
            Script::offer_zoom(&mut offered);
        }
        packs.offer(&offered);
        let run = match packs.run_detailed(&id, &self.pack_context()) {
            Ok(run) => run,
            Err(reason) => {
                self.events.push(AppEvent::PackRefused(reason));
                return self.open_pack_status();
            },
        };
        // Reject the whole batch before an unused argument turns a
        // targeted request into a default action.
        if let Some(reason) = run.invocations.iter()
            .find_map(|call| page_zoom::argument(&call.id, &call.arguments).err()) {
            packs.note_refusal(reason.clone());
            self.events.push(AppEvent::PackRefused(reason));
            return vec![Effect::Redraw];
        }
        let author =
            mere::model::author::Author::script(run.pack.clone(), run.digest()).via("turnstone");
        let before = self.journal_high_water();
        let map = self.graph_runtimes.graph().clone();
        let as_pack = crate::host_journal::AuthorRestore::enter(self.journal.clone(), author);
        let effects = self.dispatch_pack_requests(&id, &run.invocations, &packs);
        drop(as_pack);
        let (mut effects, dispatched) = effects;
        if dispatched > 0 {
            packs.record_run(
                &run,
                RunOutcome {
                    target: Some(format!("session:{}", self.session_id.as_uuid())),
                    changed: crate::behaviors::changed_nodes(self, before, &run.pack),
                    receipt: crate::let_in::receipt(self, &map, before, &run.pack),
                },
            );
        }
        if dispatched == run.invocations.len() {
            self.events.push(AppEvent::PackRan {
                id,
                requests: dispatched,
            });
            effects.push(Effect::Redraw);
        } else {
            effects.extend(self.open_pack_status());
        }
        effects
    }

    fn journal_high_water(&self) -> u64 {
        match self.journal.lock() {
            Ok(journal) => journal.high_water(),
            Err(poisoned) => poisoned.into_inner().high_water(),
        }
    }

    /// Carry out a pack's requests in order, stopping at the first refused one.
    fn dispatch_pack_requests(
        &mut self,
        id: &str,
        invocations: &[cambium::Invocation],
        packs: &crate::command_packs::PackHost,
    ) -> (Vec<Effect>, usize) {
        let mut effects = Vec::new();
        for (done, invocation) in invocations.iter().enumerate() {
            if let Ok(Some(stop)) = page_zoom::argument(&invocation.id, &invocation.arguments) {
                if let Some(Action::PageZoomSet { target, .. }) = self.surface_action("page:zoom-reset") {
                    effects.extend(self.program_action(Action::PageZoomSet {
                        target, ask: crate::action::PageZoomAsk::To(stop),
                    }));
                    continue;
                }
                let line = format!("{id} refused: page zoom no longer offered");
                packs.note_refusal(line.clone());
                self.events.push(AppEvent::PackRefused(line));
                return (effects, done);
            }
            let catalog = self.command_catalog();
            let refusal = match catalog.set.get(&invocation.id) {
                None => Some("is no longer offered".to_string()),
                Some(command)
                    if command.category == CONTEXT_COMMANDS
                        && catalog
                            .action(&invocation.id)
                            .and_then(crate::action::placement_id)
                            .as_deref()
                            != Some(invocation.id.as_str()) =>
                {
                    Some("is a context row, not a command".to_string())
                },
                Some(_) if invocation.id.starts_with("workflow:") => Some("is a workflow; a pack cannot borrow its commands".to_string()),
                Some(command) if command.category == PACK_CATEGORY => {
                    Some("is a pack command; packs do not run packs".to_string())
                },
                Some(command) => command.disabled_reason.clone(),
            };
            let action = catalog.action(&invocation.id).cloned();
            match (refusal, action) {
                (None, Some(action)) => effects.extend(self.program_action(action)),
                (reason, _) => {
                    let line = format!(
                        "{id} refused: request {} {}",
                        invocation.id,
                        reason.unwrap_or_else(|| "has no action".into())
                    );
                    packs.note_refusal(line.clone());
                    self.events.push(AppEvent::PackRefused(line));
                    return (effects, done);
                },
            }
        }
        (effects, invocations.len())
    }

    pub(super) fn forget_command_pack(&mut self, path: String) -> Vec<Effect> {
        if let Some(packs) = &self.packs {
            packs.forget_held(std::path::Path::new(&path));
        }
        self.pack_outcome(Ok(()))
    }

    pub(super) fn change_pack(
        &mut self,
        change: impl FnOnce(&crate::command_packs::PackHost) -> Result<(), String>,
    ) -> Vec<Effect> {
        let result = self.packs.as_deref().map_or(Ok(()), change);
        self.pack_outcome(result)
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
            ("Reseed layout", "turnstone:reseed-layout", "demo-pack:reload"),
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

    #[test]
    fn a_node_a_pack_changed_leads_back_to_its_bytes_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let root = copy_fixture(dir.path());
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://example.com/start".into()));
        let node = app.graph_runtimes.focused_member().unwrap();
        let before = app.journal_high_water();
        let catalog = app.command_catalog();
        let delete = catalog
            .set
            .commands()
            .iter()
            .map(|command| command.id.clone())
            .find(|id| catalog.action(id) == Some(&Action::DeleteFocusedNode))
            .unwrap();
        let script = format!("command({delete:?}, \"\")\n");
        std::fs::write(root.join("fit.lua"), &script).unwrap();
        let manifest = std::fs::read_to_string(root.join("mod.toml")).unwrap();
        let wide = r#"["Curation", "DomainTruth", "ExternalEffect"]"#;
        std::fs::write(root.join("mod.toml"), manifest.replace(r#"["Curation"]"#, wide)).unwrap();
        let host = crate::command_packs::open(dir.path());
        host.install(&root, Level::Conformant).unwrap();
        app.packs = Some(std::sync::Arc::new(host));
        let effects = app.update(Action::RunPackCommand {
            id: "demo-pack:fit".into(),
        });
        let removed = effects.into_iter().find_map(|effect| match effect {
            Effect::RecordDeleted { record } => Some(record),
            _ => None,
        });

        let mut written = app.journal.lock().unwrap().entries().to_vec();
        written.retain(|entry| entry.seq > before);
        assert!(!written.is_empty(), "{:?}", app.pack_status_lines());
        let digest = app.packs.as_ref().unwrap().rows()[0].digest.clone();
        for entry in &written {
            assert_eq!(entry.author.id, "demo-pack");
            assert_eq!(entry.author.version.as_deref(), Some(digest.as_str()));
        }
        // The person is the author again once the pack is done.
        assert_eq!(app.journal.lock().unwrap().author().id, "user");
        app.apply_update(crate::action::Update::BinListed {
            records: vec![removed.unwrap()],
        });
        app.update(Action::RecoverDeletedNode(node));
        assert_eq!(app.graph_runtimes.focused_member(), Some(node));
        let shown = crate::inspector_view::inspector_lines(&app).join("\n");
        assert!(shown.contains(&format!("demo-pack: {digest}")), "{shown}");

        std::fs::write(root.join("fit.lua"), "-- edited\n").unwrap();
        let again = crate::command_packs::open(dir.path());
        let run = again.runs_that_changed(&node.to_string()).remove(0);
        assert_eq!(run.digest, digest);
        assert_eq!(again.kept_pack(&run.digest).unwrap().files()["fit.lua"], script.as_bytes());
        assert_eq!(again.listing().held.len(), 1);
    }

    #[test]
    fn a_paused_pack_leaves_the_menus_and_its_changes_can_be_undone() {
        use crate::let_in::LetIn;
        let dir = tempfile::tempdir().unwrap();
        let root = copy_fixture(dir.path());
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://example.com/start".into()));
        let node = app.graph_runtimes.focused_member().unwrap();
        let catalog = app.command_catalog();
        let delete = catalog
            .set
            .commands()
            .iter()
            .map(|command| command.id.clone())
            .find(|id| catalog.action(id) == Some(&Action::DeleteFocusedNode))
            .unwrap();
        std::fs::write(root.join("fit.lua"), format!("command({delete:?}, \"\")\n")).unwrap();
        let manifest = std::fs::read_to_string(root.join("mod.toml")).unwrap();
        let wide = r#"["Curation", "DomainTruth", "ExternalEffect"]"#;
        std::fs::write(root.join("mod.toml"), manifest.replace(r#"["Curation"]"#, wide)).unwrap();
        let host = crate::command_packs::open(dir.path());
        host.install(&root, Level::Conformant).unwrap();
        app.packs = Some(std::sync::Arc::new(host));
        let run = Action::RunPackCommand { id: "demo-pack:fit".into() };
        let who = LetIn::Pack("demo-pack".into());

        app.update(Action::SetLetInPaused { who: who.clone(), paused: true });
        assert!(app.command_catalog().set.get("demo-pack:fit").is_none());
        app.update(run.clone());
        assert!(app.graph_runtimes.graph().get_node_by_id(node).is_some());

        app.update(Action::SetLetInPaused { who: who.clone(), paused: false });
        app.update(run);
        assert!(app.graph_runtimes.graph().get_node_by_id(node).is_none());
        assert_eq!(crate::let_in::listing(&app).packs["demo-pack"].undoable, 1);
        app.update(Action::UndoLetInChanges { who });
        assert!(app.graph_runtimes.graph().get_node_by_id(node).is_some());
        let changes = &crate::let_in::listing(&app).packs["demo-pack"];
        assert_eq!((changes.undoable, changes.undone), (0, 1));
    }
}
