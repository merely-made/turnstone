use super::*;

impl App {
    pub(in super::super) fn lower_denizen_actions(
        &mut self,
        run_id: servitor::RunId,
        subject: servitor::Subject,
        label: String,
        actions: Vec<Action>,
    ) -> (Vec<Effect>, bool) {
        let session = self.session_id;
        let ticket = match self.resident_runs.reducer(run_id) {
            Ok(run) if run.ticket().binding.subject == subject => run.ticket().clone(),
            _ => {
                self.events.push(AppEvent::DenizenRefused(format!(
                    "{label}: missing or mismatched run ticket"
                )));
                return (vec![Effect::Redraw], true);
            },
        };
        let member = uuid::Uuid::from_bytes(ticket.binding.id.0);
        let author = mere::model::author::Author::script(
            subject.to_hex(),
            crate::resident_admission::revision_text(&ticket.binding.revision),
        )
        .via("turnstone");

        let origin = self.behavior_execution_origin();
        if origin.is_none() {
            self.refuse_behavior("participant lowering has no accepted graph binding".into());
            return (vec![Effect::Redraw], true);
        }

        let _restore_author =
            crate::host_journal::AuthorRestore::enter(self.journal.clone(), author);
        let mut effects = Vec::new();
        let mut refused = false;
        for action in actions {
            if self.session_id != session || self.behavior_execution_origin() != origin {
                self.events.push(AppEvent::DenizenRefused(format!(
                    "{label}: session or graph runtime changed during run"
                )));
                refused = true;
                break;
            }
            self.denizens.authority.set_now(crate::denizen::now_ms());
            let current = self
                .denizens
                .residents
                .get(&member)
                .map(|resident| &resident.binding);
            let validation = current
                .ok_or_else(|| "resident disappeared".to_string())
                .and_then(|binding| {
                    servitor::revalidate(&ticket, binding, &self.denizens.authority, &[])
                        .map_err(|reason| format!("run invalidated: {reason:?}"))
                });
            if let Err(reason) = validation {
                self.events
                    .push(AppEvent::DenizenRefused(format!("{label}: {reason}")));
                refused = true;
                break;
            }
            if let Err(reason) =
                crate::ring::emit_allowed(&self.denizens.authority, subject, &action)
            {
                self.events.push(AppEvent::DenizenRefused(format!(
                    "{label}: action refused: {reason}"
                )));
                refused = true;
                break;
            }
            effects.extend(self.update(action));
        }
        if !refused {
            self.events.push(AppEvent::DenizenRan(label));
        }
        effects.push(Effect::SaveSession);
        effects.push(Effect::Redraw);
        (effects, refused)
    }

    pub fn denizen_actions(&self) -> Vec<(String, Action)> {
        let mut rows = Vec::new();
        if let Some(pending) = &self.pending_install {
            rows.push((
                crate::denizen::review_line(pending),
                Action::ConfirmInstallDenizen,
            ));
            rows.push((
                format!("Cancel install {}", pending.label),
                Action::CancelInstallDenizen,
            ));
        }
        let mut residents: Vec<_> = self.denizens.residents.iter().collect();
        residents.sort_by(|(_, a), (_, b)| a.label.cmp(&b.label));
        for (member, resident) in residents {
            rows.push((
                format!("Run {}", resident.label),
                Action::RunDenizen { member: *member },
            ));
            rows.push((
                format!("Uninstall {}", resident.label),
                Action::UninstallDenizen { member: *member },
            ));
            let who = crate::let_in::LetIn::Resident(*member);
            let paused = resident.binding.lifecycle == servitor::resident::Lifecycle::Paused;
            rows.push((
                format!("{} {}", if paused { "Resume" } else { "Pause" }, resident.label),
                Action::SetLetInPaused { who, paused: !paused },
            ));
            let record = self.denizens.admissions.get(*member);
            if let Some(previous) = record.and_then(|record| record.previous.as_ref()) {
                let version = previous.release.as_ref().map_or_else(
                    || "the earlier version".to_string(),
                    |release| format!("version {}", release.version),
                );
                rows.push((
                    format!("Take {} back to {version}", resident.label),
                    Action::GoBackDenizen { member: *member },
                ));
            }
        }
        rows
    }

    pub fn session_actions(&self) -> Vec<(String, Action)> {
        let mut rows = self.denizen_actions();
        let mut others: Vec<_> = self
            .sessions
            .iter()
            .filter(|(id, _)| *id != self.session_id)
            .collect();
        others.sort_by_key(|(_, m)| std::cmp::Reverse(m.updated_at));
        rows.extend(others.into_iter().map(|(id, _)| {
            (
                format!("Switch to session {}", self.session_label(id)),
                Action::SwitchSession(id),
            )
        }));
        rows.extend(self.pane_section_actions());
        rows
    }

    pub fn available_actions(&self) -> Vec<(String, Action)> {
        tell_rows_apart::tell_rows_apart(self.offered_rows())
    }

    fn offered_rows(&self) -> Vec<(String, Action)> {
        if self.session_load_refused() {
            let mut rows = vec![
                (
                    "Retry session".into(),
                    Action::SwitchSession(self.session_id),
                ),
                ("New session".into(), Action::NewSession),
            ];
            rows.extend(
                self.sessions
                    .iter()
                    .filter(|(id, _)| *id != self.session_id)
                    .map(|(id, _)| {
                        (
                            format!("Switch to session {}", self.session_label(id)),
                            Action::SwitchSession(id),
                        )
                    }),
            );
            return rows;
        }
        let mut rows = self.session_actions();
        self.site_rows(&mut rows);
        rows.extend(
            self.connect_selected()
                .map(|action| ("Show how these connect".to_string(), action)),
        );
        if let Some(target) = self.forme_card_target() {
            rows.push((
                "Preview reading layout".into(),
                Action::FocusCard(crate::focus_card::Command::Peek(target.clone())),
            ));
            rows.push((
                "Enter reading layout".into(),
                Action::FocusCard(crate::focus_card::Command::EnterLayout(target)),
            ));
        }
        #[cfg(all(windows, feature = "scry"))]
        if let Some(member) = self.page_practice_target() {
            use crate::action::PageMediaCommand::*;
            for (label, command) in [
                ("Mark in on playing media", MarkIn),
                ("Mark out on playing media", MarkOut),
                ("Send marked audio to Woodshed", Send),
                ("Discard page audio marks", Cancel),
            ] {
                rows.push((label.to_owned(), Action::PageMedia { member, command }));
            }
        }
        #[cfg(all(windows, feature = "scry"))]
        if let Some(member) = self.web_page_member()
            && self.page_practice_target().is_none()
            && self.engine_inventory.iter().any(|engine| {
                engine.id == inker::routing::ENGINE_SCRYING_WEB
                    && engine.availability.is_selectable()
            })
        {
            rows.push((
                "Open page with System webview".into(),
                Action::SetViewerOverride {
                    member,
                    viewer: Some(inker::routing::ENGINE_SCRYING_WEB.into()),
                },
            ));
        }
        if let Some(action) = self.producer_retention_action() {
            rows.push(action);
        }
        if let Some((member, _)) = self.browser_command_target()
            && let Ok(target) = self.source_capture_target(member)
        {
            rows.push((
                target.keep_label().into(),
                Action::CaptureSourceDocument { target },
            ));
        }
        if let Some((node, _)) = self.browser_command_target()
            && let Some(reader) = self.saved_readers.get(&node)
            && let Some(admission) = self
                .saved_source_admissions()
                .into_iter()
                .find(|a| a.key == reader.target.key)
            && fetch::peer::is_address(&admission.url)
        {
            if reader.target.selector.is_some() {
                let mut target = reader.target.clone();
                target.selector = None;
                rows.push((
                    "Reopen kept edition".into(),
                    Action::OpenSavedSource(target),
                ));
            }
            rows.push((
                "Open current version".into(),
                Action::OpenAddress(admission.url),
            ));
        }
        let mut retries: Vec<_> = self
            .source_captures
            .values()
            .filter(|attempt| {
                attempt.request.session == self.session_id
                    && attempt.admitted
                    && matches!(
                        attempt.phase,
                        crate::source_capture::CapturePhase::Failed
                            | crate::source_capture::CapturePhase::Recoverable
                    )
            })
            .collect();
        retries.sort_by_key(|attempt| {
            (
                attempt
                    .request
                    .source
                    .as_ref()
                    .map(|source| source.acquired_at_ms),
                attempt.request.id,
            )
        });
        rows.extend(retries.into_iter().enumerate().map(|(index, attempt)| {
            (
                format!("Retry source save {}: {}", index + 1, attempt.request.url),
                Action::RetrySourceDocumentCapture {
                    request: attempt.request.id,
                },
            )
        }));
        if self.shared_difference.is_some() {
            rows.extend(crate::trail_pane::VERSIONS.map(|(label, side)| {
                (label.to_string(), Action::KeepSessionVersion(side))
            }));
        }
        rows.extend(self.place_founding_actions());
        rows.extend(self.place_member_actions());
        rows.extend(self.community_actions());
        rows.extend(self.place_collection_actions());
        if let Some(member) = self.graph_runtimes.focused_member()
            && !self.node_is_kept(member)
        {
            rows.push(("Keep page".to_string(), Action::KeepNode { member }));
        }
        rows.extend(self.collection_rows());
        if self.browser_command_target().is_some_and(|(member, _)| {
            matches!(
                self.content.get(member),
                Some(crate::content::NodeContent::Live)
            ) && self.content.offers(member, inker::webcue::Feature::Find)
        }) {
            rows.push(("Find in page".to_string(), Action::OpenDocumentFind));
        }
        if let Some((member, _)) = self.browser_command_target()
            && self.page_zoom_offered(member)
        {
            rows.push(("Zoom in".to_string(), Action::PageZoomIn { member }));
            rows.push(("Zoom out".to_string(), Action::PageZoomOut { member }));
            rows.push(("Reset zoom".to_string(), Action::PageZoomReset { member }));
        }
        if self.focused_address().is_some_and(|address| {
            url::Url::parse(&address).is_ok_and(|url| matches!(url.scheme(), "titan" | "spartan"))
        }) {
            rows.push((
                "Compose smolweb submission".to_string(),
                Action::ComposeFocusedSmolwebSubmission,
            ));
        }
        if self
            .browser_command_target()
            .is_some_and(|(_, address)| crate::nomadnet::is_micron_address(&address))
        {
            rows.push((
                "Fill Micron form".to_string(),
                Action::ComposeFocusedMicronForm,
            ));
        }
        if self.clip_export_target().is_ok() {
            rows.push(("Export retained clip".into(), Action::ChooseClipExportFile));
        }
        if let Some(choice) = self.offered_research_note() {
            rows.push((choice.use_label(), Action::ChooseResearchNote { choice }));
        }
        rows.extend(crate::action::palette_actions());
        rows.extend(self.pack_rows());
        rows.extend(self.runtime_pane_rows());
        rows
    }

    pub(crate) fn command_catalog(&self) -> CommandCatalog {
        let catalog = self.available_actions();
        let packs = if self.session_load_refused() {
            0
        } else {
            self.pack_rows().len() + self.runtime_pane_rows().len()
        };
        let contextual = if self.session_load_refused() {
            catalog.len()
        } else {
            catalog
                .len()
                .saturating_sub(crate::action::palette_actions().len() + packs)
        };
        let mut set = cambium::CommandSet::new().with_defaults(DEFAULT_KEPT_COMMANDS);
        let mut actions = std::collections::HashMap::new();
        let mut ids = std::collections::HashMap::new();
        for (index, (label, action)) in catalog.into_iter().enumerate() {
            if ids.contains_key(&label) {
                continue;
            }
            if let Action::RunPackCommand { id } = &action {
                let Some(mut command) = self.pack_command(id) else {
                    continue;
                };
                command.label = label.clone();
                if set.get(&command.id).is_none() {
                    ids.insert(label, command.id.clone());
                    actions.insert(command.id.clone(), action);
                    set.register(command);
                }
                continue;
            }
            let shared = (index >= contextual)
                .then(|| crate::action::shared_command_id(&action))
                .flatten();
            let (effect, destructive) = crate::action::command_metadata(&action);
            let mut command = match shared.and_then(cambium::catalogue::command) {
                Some(command) => command,
                None => {
                    let category = if index < contextual {
                        CONTEXT_COMMANDS
                    } else {
                        STATIC_COMMANDS
                    };
                    // Owner-provided verbs can have stable ids without
                    // being part of Cambium's built-in vocabulary.
                    let id = shared.unwrap_or(&label);
                    cambium::Command::new(id, label.clone(), category, effect)
                },
            };
            command.effect = effect;
            command.destructive = destructive;
            if set.get(&command.id).is_some() {
                continue;
            }
            ids.insert(label, command.id.clone());
            actions.insert(command.id.clone(), action);
            set.register(command);
        }
        CommandCatalog { set, actions, ids }
    }

    pub(crate) fn command_lane(
        &self,
        menu: &cambium::MenuSession,
        rows: usize,
    ) -> Vec<(String, Action)> {
        let catalog = self.command_catalog();
        let mut lane: Vec<(String, Action)> = menu
            .rows(&catalog.set, &self.command_choices)
            .into_iter()
            .filter_map(|command| {
                catalog
                    .action(&command.id)
                    .map(|action| (command.label.clone(), action.clone()))
            })
            .collect();
        if menu.query.trim().is_empty() && !menu.all {
            lane.truncate(rows.saturating_sub(1).max(1));
            lane.push((ALL_COMMANDS_ROW.to_string(), Action::OmnibarShowAllCommands));
        }
        lane
    }

    pub(crate) fn command_keep_states(&self) -> CommandKeepStates {
        let catalog = self.command_catalog();
        let kept: std::collections::HashSet<&str> = catalog
            .set
            .kept(&self.command_choices)
            .into_iter()
            .map(|command| command.id.as_str())
            .collect();
        CommandKeepStates {
            registered: catalog
                .set
                .commands()
                .iter()
                .map(|command| command.label.clone())
                .collect(),
            kept: catalog
                .set
                .commands()
                .iter()
                .filter(|command| kept.contains(command.id.as_str()))
                .map(|command| command.label.clone())
                .collect(),
        }
    }

    pub(in super::super) fn toggle_command_kept(&mut self, label: &str) -> Vec<Effect> {
        let catalog = self.command_catalog();
        let Some(id) = catalog.id_of(label) else {
            return vec![Effect::Redraw];
        };
        let kept = catalog
            .set
            .kept(&self.command_choices)
            .iter()
            .any(|command| command.id == id);
        if kept {
            catalog.set.remove(&mut self.command_choices, id);
        } else {
            catalog.set.add(&mut self.command_choices, id);
        }
        self.events.push(AppEvent::CommandKept {
            label: label.to_string(),
            kept: !kept,
        });
        self.recompute_omnibar_suggestions();
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(in super::super) fn record_command_use(&mut self, label: &str) {
        let catalog = self.command_catalog();
        if let Some(id) = catalog.id_of(label) {
            catalog.set.record_use(&mut self.command_choices, id);
        }
    }

    pub(in super::super) fn place_founding_actions(&self) -> Vec<(String, Action)> {
        let rows: &[(&str, Action)] = if self.place.binding().is_some() {
            &[
                ("Export place card", Action::BeginExportPlaceCard),
                ("Refresh place contact", Action::BeginRefreshPlaceContact),
                ("Invite to place", Action::BeginInviteToPlace),
                (
                    "Invite to place as reader",
                    Action::BeginInviteToPlaceAsReader,
                ),
                ("Send place message", Action::BeginSendPlaceMessage),
                ("Share focused node", Action::ShareFocusedNode),
            ]
        } else {
            &[
                ("Found place", Action::BeginFoundPlace),
                ("Join place", Action::BeginJoinPlaceFile),
                ("Offer place pre-key", Action::BeginOfferPlacePrekey),
            ]
        };
        let mut rows: Vec<(String, Action)> = rows
            .iter()
            .map(|(label, action)| (label.to_string(), action.clone()))
            .collect();
        if self.place.binding().is_some() {
            rows.extend(self.catalogue_actions());
        }
        if !self.place.local_rendezvous().is_empty() {
            rows.push((
                "Copy local rendezvous".to_string(),
                Action::CopyLocalRendezvous,
            ));
        }
        rows
    }

    pub(in super::super) fn place_member_actions(&self) -> Vec<(String, Action)> {
        use crate::place::{PlaceMemberAccess, PlaceState};
        let PlaceState::Offline { snapshot, .. } = &self.place else {
            return Vec::new();
        };
        let local = snapshot.personae_root;
        if !snapshot
            .members
            .iter()
            .any(|member| member.root == local && member.access == PlaceMemberAccess::Manage)
        {
            return Vec::new();
        }
        snapshot
            .members
            .iter()
            .filter(|member| member.root != local)
            .map(|member| {
                (
                    format!(
                        "Revoke place member {} ({})",
                        &crate::place::hex32(&member.root)[..8],
                        member.access.label()
                    ),
                    Action::RevokePlaceMember {
                        member: member.root,
                    },
                )
            })
            .collect()
    }
}
