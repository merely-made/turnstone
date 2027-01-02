use super::*;
use crate::place::catalogue::CatalogueAction as SiteAction;

impl App {
    pub(super) fn write_note(&mut self, url: String, body: String) -> Vec<Effect> {
        let key = self.graph_runtimes.visit(&url);
        let Some(member) = self
            .graph_runtimes
            .graph()
            .get_node(key)
            .map(|node| node.id)
        else {
            return vec![Effect::Redraw];
        };
        let _ = self.graph_runtimes.set_node_body_for(member, Some(body));
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(crate) fn record_event(&mut self, event: crate::observe::AppEvent) {
        self.events.push(event);
    }

    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        if matches!(
            &action,
            Action::OpenAddress(_)
                | Action::FollowContentLink { .. }
                | Action::OpenFormAnswer { .. }
                | Action::OpenSavedSource(_)
                | Action::NavBack
                | Action::NavForward
                | Action::TabHistory(_)
                | Action::HistoryTo(_)
                | Action::Reload
                | Action::Stop
        ) {
            self.next_place_request = self.next_place_request.wrapping_add(1);
        }
        if self.session_load_refused()
            && !matches!(
                &action,
                Action::NewSession
                    | Action::SwitchSession(_)
                    | Action::OmnibarOpen { .. }
                    | Action::OmnibarOpenAt { .. }
                    | Action::OmnibarClose
                    | Action::OmnibarInsert(_)
                    | Action::OmnibarEdit(_)
                    | Action::OmnibarMove(_)
                    | Action::OmnibarCommitRow(_)
                    | Action::OmnibarShowAllCommands
                    | Action::OmnibarCommit
            )
        {
            return vec![Effect::Redraw];
        }
        let records_visit = matches!(
            &action,
            Action::OpenAddress(_)
                | Action::FollowContentLink { .. }
                | Action::OpenFormAnswer { .. }
        );
        if records_visit || matches!(&action, Action::WorkbenchActivate(_)) {
            self.capture_scope_origin();
        }
        let mut effects = self.dispatch(action);
        if records_visit {
            self.record_scope_current();
            effects.push(Effect::SaveReadingPreferences);
        }
        if !self.session_load_refused() {
            effects.extend(crate::behaviors::drain(self));
        }
        effects.extend(self.invalidate_saved_readers());
        self.refresh_connection();
        self.sync_research_context();
        effects.extend(self.invalidate_research_search());
        effects.extend(self.invalidate_research_clip_readers());
        effects
    }

    pub(super) fn dispatch(&mut self, action: Action) -> Vec<Effect> {
        if self.history_page.open
            && matches!(
                &action,
                Action::OpenAddress(_)
                    | Action::FollowContentLink { .. }
                    | Action::SwitchSession(_)
                    | Action::NewSession
                    | Action::Activity(..)
            )
        {
            let _ = self.history_page.close();
        }
        match action {
            Action::Reading(action) => self.read_action(action),
            Action::OpenThemeWorkshop => vec![Effect::OpenThemeWorkshop],
            Action::ImportGeminiLogin => self.import_gemini_login(),
            Action::KeepGeminiLogin { origin, public_key } => self.keep_gemini_login(origin, public_key),
            Action::OpenAlembicWorkshop => vec![Effect::OpenAlembicWorkshop],
            Action::OpenAddress(url) => self.open_address(url),
            Action::FollowContentLink {
                source,
                url,
                new_surface,
                asker,
            } => self.open_address_from_link(source, url, new_surface, asker),
            Action::OpenFormAnswer { url, asker } => self.open_form_answer(url, asker),
            Action::OpenResidentGraphPrompt => {
                let mut effects = self.open_omnibar(false);
                effects.extend(self.update(Action::OmnibarInsert(
                    crate::resident_graph::ADDRESS_PREFIX.into(),
                )));
                effects
            },
            Action::RetainProducerSelection { choice, selection } => {
                self.retain_producer_selection(choice, selection)
            },
            Action::ChooseClipPackageFile => vec![Effect::ChooseClipPackageFile],
            Action::ImportClipPackage(path) => vec![Effect::ImportClipPackage(path)],
            Action::ShareSignedClip => vec![Effect::ShareSignedClip],
            Action::ShareSignedFolder => vec![Effect::ShareSignedFolder],
            Action::People(command) => vec![Effect::People(command)],
            Action::ChooseClipExportFile => self.choose_retained_clip_export(),
            Action::ExportClipPackage {
                clip,
                path,
                replace,
            } => {
                vec![Effect::ExportClipPackage {
                    clip,
                    path,
                    replace,
                }]
            },
            Action::ComposeFocusedSmolwebSubmission => self.compose_focused_smolweb_submission(),
            Action::ComposeFocusedMicronForm => self.compose_focused_micron_form(),
            Action::BeginSmolwebSubmission { source, target } => {
                self.begin_smolweb_submission(source, target)
            },
            Action::SmolwebSubmissionFile {
                name,
                bytes,
                suggested_mime,
            } => self.set_smolweb_submission_file(name, bytes, suggested_mime),
            Action::ContentNavigationCommitted { member, url } => {
                self.commit_content_navigation(member, url)
            },
            Action::ContentTitleChanged { member, title } => self.set_content_title(member, title),
            Action::OpenDocumentFind => self.open_document_find(),
            Action::CloseDocumentFind => self.close_document_find(),
            Action::EditDocumentFind(input) => self.edit_document_find(input),
            Action::StepDocumentFind(direction) => self.step_document_find(direction),
            Action::PageZoomIn { member } => self.page_zoom_in(member),
            Action::PageZoomOut { member } => self.page_zoom_out(member),
            Action::PageZoomReset { member } => self.page_zoom_reset(member),
            Action::PageZoomSet { target, ask } => self.page_zoom(target, ask),
            Action::PageMedia { member, command } => {
                if self.page_practice_target() == Some(member) {
                    vec![Effect::PageMedia { member, command }]
                } else {
                    vec![Effect::Redraw]
                }
            },
            Action::CapturePage { member } => vec![Effect::CaptureContent { node: member }],
            Action::CaptureSourceDocument { target } => self.begin_source_capture(target),
            Action::RetrySourceDocumentCapture { request } => self.retry_source_capture(request),
            Action::CheckKeptSignature {
                pane,
                target,
                choice,
            } => {
                if self.admits_neighborhood_validation(pane, &target.source) {
                    vec![Effect::CheckKeptSignature {
                        pane,
                        target,
                        choice,
                    }]
                } else {
                    Vec::new()
                }
            },
            Action::ValidateKeptSource {
                pane,
                source,
                shapes,
            } => self.validate_kept_source(pane, source, shapes),
            Action::InspectKeptIdentity {
                pane,
                source,
                keep_documents,
            } => self.inspect_kept_identity(pane, source, keep_documents),
            Action::RevealValidationEvidence { pane, target } => {
                self.reveal_validation_evidence(pane, target)
            },
            Action::SearchSavedSources => self.search_saved_sources(),
            Action::ResearchSearch(command) => self.research_search_command(command),
            Action::ResearchStructured(command) => self.research_structured_command(command),
            Action::OpenSavedSource(target) => self.open_saved_source(target),
            Action::ChoosePermission { request, choice } => self.choose_permission(request, choice),
            Action::FocusAuthenticationField(field) => self.focus_authentication_field(field),
            Action::InsertAuthentication(text) => self.insert_authentication(text),
            Action::BackspaceAuthentication => self.backspace_authentication(),
            Action::ToggleAuthenticationMemory => self.toggle_authentication_memory(),
            Action::SubmitAuthentication { request } => self.submit_authentication(request),
            Action::CancelAuthentication { request } => self.cancel_authentication(request),
            Action::Scope(command) => self.scope_command(command),
            Action::FocusCard(command) => self.focus_card_command(command),
            Action::ShowConnection(command) => self.connection_command(command),
            Action::SelectScopeMere(id) => self.select_scope_mere(id),
            Action::HistoryTo(stop) => self.history_to(stop),
            Action::TabHistory(forward) => self.tab_history(forward),
            Action::HistoryMenu(forward) => {
                self.personal.history(forward,self.navigation_origin());
                vec![Effect::Redraw]
            },
            Action::CustomizeControls(id) => {
                self.personal.edit(id);
                self.summon_pane(crate::panes::PaneKindId::new(crate::panes::kind::SETTINGS))
            },
            Action::InvokeNamed(id) => self.control_request(id),
            Action::NavBack => self.history_command(false),
            Action::NavForward => self.history_command(true),
            Action::Reload => self.reload_focused(),
            Action::Stop => self.stop_focused(),
            Action::KeepNode { member } => self.keep_node(member),
            Action::KeepLink { source, url } => self.keep_link(source, url),
            Action::CopyText(text) => vec![Effect::CopyText(text), Effect::Redraw],
            Action::SubscribeFocusedFeed { period } => self.subscribe_focused_feed(period),
            Action::UnsubscribeFocusedFeed => self.unsubscribe_focused_feed(),
            Action::RefreshFeeds => self.refresh_feeds(),
            Action::MarkFocusedFeedEntryRead => self.mark_focused_feed_entry_read(),
            action @ (Action::FoldSelection
            | Action::ExpandFold
            | Action::ExpandAllFolds
            | Action::UndoFold
            | Action::RedoFold) => self.edit_graph_folds(action),
            action @ (Action::ResetToSeed
            | Action::SetSeed
            | Action::RestoreRecipeSeed
            | Action::ToggleForegroundPin
            | Action::DismissRetained
            | Action::GrowTiles
            | Action::ShrinkTiles
            | Action::ToggleTerritory) => self.edit_graph_scene(action),
            Action::ReseedLayout => self.reseed_layout(),
            Action::SetLayoutStrategy(id) => self.set_layout_strategy(id),
            action @ (Action::SetPhysicsLaw(_)
            | Action::SetPhysicsOverlay(_, _)
            | Action::SetPhysicsKindSource(_)
            | Action::SetPhysicsMassSource(_)
            | Action::SetPhysicsDepthSource(_)
            | Action::ApplyPhysicsProfile(_)
            | Action::TogglePhysics) => self.edit_graph_physics(action),
            action @ (Action::SetPhysicsRole(_)
            | Action::SetPhysicsRoleGroups(_)
            | Action::ApplyPhysicsMix(_)
            | Action::ApplyPhysicsGrouping(_)
            | Action::ApplyPhysicsSchedule(_)
            | Action::UseSingleLaw
            | Action::SetPhysicsSpeed(_)) => self.compose_graph_physics(action),
            Action::ToggleIsometric => self.edit_command_pane_camera(|canvas| {
                let on = !canvas.is_isometric();
                canvas.set_isometric(on);
            }),
            Action::OrbitBy(delta) => {
                self.edit_command_pane_camera(|canvas| canvas.orbit_by(delta))
            },
            Action::TiltBy(delta) => self.edit_command_pane_camera(|canvas| {
                let tilt = canvas.tilt();
                canvas.set_tilt(tilt + delta);
            }),
            Action::ToggleHeightByDegree => self.toggle_command_pane_height_by_degree(),
            Action::FitView => {
                if let Some(pane) = self.graph_command_pane() {
                    self.with_graph_pane(pane, |canvas| canvas.fit_visible());
                    self.graph_views.request_fit(pane);
                }
                vec![Effect::Redraw]
            },
            Action::ToggleSizeByRecency => self.toggle_size_by_recency(),
            Action::SaveSession => vec![Effect::SaveSession],
            Action::BeginFoundPlace => self.begin_place_prompt(crate::ui::PlacePrompt::FoundPlace),
            Action::FoundPlace { name } => self.found_place(name),
            Action::BeginExportPlaceCard => {
                self.begin_place_prompt(crate::ui::PlacePrompt::ExportCard)
            },
            Action::ExportPlaceCard { path } => self.export_place_card(path),
            Action::BeginRefreshPlaceContact => {
                self.begin_place_prompt(crate::ui::PlacePrompt::RefreshContact)
            },
            Action::RefreshPlaceContact { path } => self.refresh_place_contact(path),
            Action::ReconnectPlaceWithCard {
                session,
                generation,
                card,
            } => {
                if session != self.session_id || self.place.generation() != Some(generation) {
                    Vec::new()
                } else {
                    self.reconnect_place_with_contact(Some(card))
                }
            },
            Action::BeginOfferPlacePrekey => {
                self.begin_place_prompt(crate::ui::PlacePrompt::OfferPrekey)
            },
            Action::OfferPlacePrekey { path } => self.offer_place_prekey(path),
            Action::OfferPlacePrekeyForCard { card, out } => {
                self.offer_place_prekey_for_card(card, out)
            },
            Action::BeginInviteToPlace => self.begin_place_prompt(crate::ui::PlacePrompt::Invite),
            Action::BeginInviteToPlaceAsReader => {
                self.begin_place_prompt(crate::ui::PlacePrompt::InviteReader)
            },
            Action::InviteToPlace {
                path,
                access,
                lifetime_ms,
            } => self.invite_to_place(path, access, lifetime_ms),
            Action::InviteToPlaceWithPrekey {
                prekey,
                out,
                access,
                lifetime_ms,
            } => self.invite_to_place_with_prekey(prekey, out, access, lifetime_ms),
            Action::RevokePlaceMember { member } => self.revoke_place_member(member),
            Action::BeginJoinPlaceFile => self.begin_place_prompt(crate::ui::PlacePrompt::Join),
            Action::JoinPlaceFile { path } => self.join_place_file(path),
            Action::BeginSendPlaceMessage => {
                self.begin_place_prompt(crate::ui::PlacePrompt::SendMessage)
            },
            Action::JoinPlace(invite) => self.join_place(invite),
            Action::LeavePlace => self.leave_place(),
            Action::ForgetCommunity(moot) => self.forget_community(moot),
            Action::ReconnectPlace => self.reconnect_place(),
            Action::RejoinPlace => self.rejoin_place(),
            Action::ShowPlaceStatus => self.open_place_status(),
            Action::ShowPackStatus => self.open_pack_status(),
            Action::ModProject(step) => self.run_mod_project(step),
            Action::RunPackCommand { id } => self.run_pack_command(id),
            Action::InstallCommandPack { path, dev } => self.install_command_pack(path, dev),
            Action::ReloadCommandPack { id } => self.reload_command_pack(id),
            Action::UnloadCommandPack { id } => self.unload_command_pack(id),
            Action::ForgetCommandPack { path } => self.forget_command_pack(path),
            Action::UpdateCommandPack { id } => self.change_pack(|packs| packs.accept_update(&id)),
            Action::GoBackCommandPack { id } => self.change_pack(|packs| packs.go_back(&id)),
            Action::CheckCommandPackUpdates => self.change_pack(|packs| {
                packs.check_updates();
                Ok(())
            }),
            Action::SetUpdatePolicy(policy) => {
                self.change_pack(|packs| packs.set_update_policy(policy))
            },
            Action::SetCommandPackLevel { id, dev } => self.set_command_pack_level(id, dev),
            Action::CopyLocalRendezvous => self.copy_local_rendezvous(),
            Action::SendPlaceMessage { channel, body } => {
                self.run_place_command(crate::place::worker::PlaceCommand::SendMessage {
                    channel,
                    body,
                })
            },
            Action::ShareFocusedNode => match self.focused_address() {
                Some(address) => self
                    .run_place_command(crate::place::worker::PlaceCommand::ShareNode { address }),
                None => {
                    self.events
                        .push(AppEvent::PlaceRefused("no focused node to share".into()));
                    vec![Effect::Redraw]
                },
            },
            Action::Catalogue(SiteAction::BeginAdvertiseSite { subject }) => self
                .begin_advertise_site(
                    subject,
                    crate::place::catalogue::CatalogueVisibility::Public,
                ),
            Action::Catalogue(SiteAction::BeginProtectedSite { subject }) => self
                .begin_advertise_site(
                    subject,
                    crate::place::catalogue::CatalogueVisibility::Members,
                ),
            Action::Catalogue(SiteAction::CommitSiteAdvertisement {
                expected_address,
                subject,
                abstract_text,
                visibility,
            }) => {
                self.commit_site_advertisement(expected_address, subject, abstract_text, visibility)
            },
            Action::Catalogue(SiteAction::BrowseSites { subject }) => self.browse_sites(subject),
            Action::Catalogue(SiteAction::OpenDiscoveredSite { digest }) => {
                self.open_catalogue_site(digest)
            },
            Action::Catalogue(SiteAction::WithdrawSite { collection }) => self
                .run_place_command(crate::place::worker::PlaceCommand::WithdrawSite { collection }),
            Action::Catalogue(SiteAction::ReviewListings { digest }) => self
                .run_place_command(crate::place::worker::PlaceCommand::ReviewListings { digest }),
            Action::Catalogue(SiteAction::KeepListing(choice)) => self
                .run_place_command(crate::place::worker::PlaceCommand::KeepListing(choice)),
            Action::ResyncPlace => self.resync_place(),
            Action::SetPlaceCollection(selection) => self.set_place_collection(selection),
            Action::SearchCapturedPages => self.open_captured_pages(),
            Action::NewSession => {
                let id = Self::mint_session(&self.data_root, &mut self.sessions);
                self.enter_scope_session(id);
                vec![Effect::SwitchSession { id }]
            },
            Action::SwitchSession(id) => {
                if (id == self.session_id && !self.session_load_refused())
                    || (id != self.session_id && self.sessions.get(id).is_none())
                {
                    return vec![Effect::Redraw];
                }
                self.enter_scope_session(id);
                vec![Effect::SwitchSession { id }]
            },
            Action::InstallDenizen { path } => self.install_denizen(path),
            Action::ConfirmInstallDenizen => self.confirm_install_denizen(),
            Action::CancelInstallDenizen => {
                if self.pending_install.take().is_some() {
                    self.events
                        .push(AppEvent::DenizenRefused("cancelled".into()));
                }
                self.omnibar = OmnibarState::default();
                self.shell.close_omnibar();
                vec![Effect::Redraw]
            },
            Action::UninstallDenizen { member } => self.uninstall_denizen(member),
            Action::GoBackDenizen { member } => self.go_back_denizen(member),
            Action::SetLetInPaused { who, paused } => self.set_let_in_paused(who, paused),
            Action::UndoLetInChanges { who } => self.undo_let_in_changes(&who),
            Action::RunDenizen { member } => self.run_denizen(member),
            Action::WriteNote { url, body } => self.write_note(url, body),
            Action::RecoverSession(id) => self.recover_session(id),
            Action::KeepSessionVersion(side) => self.choose_session_version(side),
            Action::CloseSession => self.close_session(),
            Action::BeginRenameSession => self.request_sheet(crate::app::sheet::Prompt::Rename),
            Action::AnswerSheet { id, text } => self.answer_sheet(id, text),
            Action::RenameSession { id, name } => self.rename_session(id, name),
            Action::DeleteFocusedNode => self.delete_focused_node(),
            Action::RecoverDeletedNode(id) => self.recover_deleted_node(id),
            Action::EmptyRecycleBin => self.empty_recycle_bin(),
            Action::ClearSiteData => vec![Effect::ClearSiteData, Effect::Redraw],
            Action::FilterLists(crate::filter_lists::Command::Show) => {
                self.show_settings(crate::filter_lists::SECTION)
            },
            Action::FilterLists(command) => vec![Effect::FilterLists(command), Effect::Redraw],
            Action::Network(crate::network::Command::Show) => {
                self.show_settings(crate::network::SECTION)
            },
            Action::Network(command) => vec![Effect::Network(command), Effect::Redraw],
            Action::OpenRefused(node) => self.open_refused(node),
            Action::LeaveNotShown(node) => self.leave_not_shown(node),
            Action::TryAgain(node) => self.try_again(node),
            Action::NewWindow => self.new_window(),
            Action::FloatActivePane => self.float_active_pane(),
            Action::DockActivePane => self.dock_active_pane(),
            Action::TearOutActivePane => self.tear_out_active_pane(),
            Action::ReturnActivePaneToPrimary => self.return_active_pane_to_primary(),
            Action::TearOutTile { member } => self.tear_out_tile(member),
            Action::ForkNode { member } => self.fork_session_from(member),
            Action::ForkFocusedNode => match self.graph_runtimes.focused_member() {
                Some(member) => self.fork_session_from(member),
                None => Vec::new(),
            },
            Action::Site(command) => self.site_command(command),
            Action::SetViewerOverride { member, viewer } => {
                self.set_viewer_override(member, viewer)
            },
            Action::SetNodeSprite {
                member,
                data_uri,
                hull,
            } => self.set_node_sprite(member, data_uri, hull),
            Action::ToggleNodeContent => self.toggle_node_content(),
            Action::OmnibarOpen { command } => self.open_address_line(command),
            Action::OmnibarOpenAt { at, link } => self.open_context_palette(at, link),
            Action::OmnibarClose => self.close_omnibar(),
            Action::OmnibarInsert(text) => {
                self.edit_omnibar(cambium::TextCommand::Insert(text))
            },
            Action::OmnibarEdit(command) => self.edit_omnibar(command),
            Action::OmnibarMove(delta) => self.omnibar_move(delta),
            Action::OmnibarCommitRow(index) => self.omnibar_commit_row(index),
            Action::OmnibarShowAllCommands => self.show_all_commands(),
            Action::OmnibarToggleKeepRow(index) => self.toggle_keep_row(index),
            Action::OmnibarToggleKeepSelected => self.toggle_keep_row(self.omnibar.selected),
            Action::OmnibarCommit => self.commit_omnibar(),
            Action::RepeatShellEntry(id) => self.repeat_shell_entry(id),
            Action::OpenShellEntryTarget(id) => self.open_shell_entry_target(id),
            Action::SummonPane(kind) => self.summon_pane(kind),
            Action::ShowDownloads => self.show_overview_section("downloads"),
            Action::FocusMap => self.focus_workspace_map(),
            Action::Activity(role, placement) => self.activity(&role.key(), placement),
            Action::SetWorkspaceMap(map) => self.set_workspace_map(map),
            Action::ReadGraphMember(member) => self.read_graph_member(member),
            Action::NavigateRelationship(target) => self.navigate_relationship(target),
            Action::RevealRelationship(target) => self.reveal_relationship(target),
            Action::EditRelationship(edit) => self.edit_relationship(edit),
            Action::Collection(command) => self.collection_command(command),
            Action::SetPaneBinding(intent) => self.apply_pane_binding(intent),
            Action::SetSettingsPaneRecord((pane, admission, request_id, config, view)) => {
                self.set_settings_pane_record(pane, admission, request_id, config, view)
            },
            Action::RevealGraphMember(member) => self.reveal_graph_member(member),
            Action::ToggleToolPane(kind) => self.toggle_tool_pane(kind),
            Action::NamedArrangement(command) => self.named_arrangement(command),
            Action::SetPaneMinimum(change) => vec![Effect::SavePaneMinimum(change), Effect::Redraw],
            Action::SetChromeLayout(layout) => {
                let mut chrome = self.shell_chrome_config().clone();
                chrome.layout = layout;
                self.set_shell_chrome_config(chrome);
                vec![Effect::SaveChromeLayout(layout), Effect::Redraw]
            },
            Action::ChooseKnotDocumentFile { read_only } => {
                vec![Effect::ChooseKnotDocumentFile { read_only }]
            },
            Action::SetAnswerSelection {
                generation,
                expected,
                chosen,
            } => self.set_answer_selection(generation, expected, chosen),
            Action::OpenAnswers => self.open_answers(),
            #[cfg(feature = "authoring")]
            Action::ClipToNotebook { choose } => self.begin_notebook_clip(choose, false),
            #[cfg(feature = "authoring")]
            Action::ClipAndLink => self.begin_notebook_clip(false, true),
            #[cfg(feature = "authoring")]
            Action::ClipDestination { prompt, index } => self.choose_notebook_destination(prompt, index),
            Action::NewResearchNote => vec![Effect::CreateResearchNote {
                generation: self.source_capture_generation,
            }],
            Action::ChooseResearchNote { choice } => vec![Effect::ChooseResearchNote { choice }],
            Action::CommitResearchNote { choice } => self.commit_research_note(choice),
            Action::ResearchNoteCreated {
                generation,
                address,
            } => self.research_note_created(generation, address),
            Action::OpenResearchNote => self.open_research_note(),
            Action::SummonContributedPane { kind, source }
                if crate::panes::pane_definition(kind.as_str()).is_some_and(|definition| {
                    definition.renderer == crate::panes::PaneRenderer::Contributed
                        && definition.multiplicity
                            == crate::panes::PaneMultiplicity::PerSpaceAndSource
                }) =>
            {
                self.open_contributed_pane(kind, source)
            },
            Action::SummonContributedPane { kind, source } => {
                self.summon_contributed_pane(kind, source)
            },
            Action::CloseActivePane => self.close_active_pane(),
            Action::OuterWorkspace { space, event } => self.outer_workspace_event(space, event),
            Action::SetSplitRatio { space, path, ratio } => {
                if let Some(layout) = self.space_mut(space) {
                    layout.set_split_ratio(&path, ratio);
                }
                vec![Effect::Redraw]
            },
            Action::SetActivePaneDivider(ratio) => self.set_active_pane_divider(ratio),
            Action::ToggleMaximizePane => self.toggle_maximize_pane(),
            Action::TogglePaneSection { pane, section } => self.toggle_pane_section(pane, section),
            Action::MovePaneSection {
                pane,
                section,
                delta,
            } => self.move_pane_section(pane, section, delta),
            Action::OpenInWorkbench => self.open_in_workbench(),
            Action::WorkbenchActivate(member) => self.activate_workbench_member(member),
            Action::DuplicateView => self.duplicate_view(),
            Action::ViewSource => self.view_source(),
            Action::CloseWorkbenchTile => self.close_workbench_tile(),
            Action::ReopenClosedReading => self.reopen_closed_reading(),
            Action::NewTile => self.open_new_tile(),
            Action::HistoryPage(action) => self.history_page_action(action),
            Action::NextTile => self.cycle_tile(false),
            Action::PreviousTile => self.cycle_tile(true),
            Action::WorkbenchStackOnto { dragged, target } => {
                self.workbench_stack_onto(dragged, target)
            },
            Action::WorkbenchSplitBeside {
                dragged,
                target,
                axis,
                after,
            } => self.workbench_split_beside(dragged, target, axis, after),
            Action::WorkbenchSplitOut {
                dragged,
                axis,
                after,
            } => self.workbench_split_out(dragged, axis, after),
            Action::WorkbenchSetFractions { path, fractions } => {
                if let Some(owner) = self.workbench_owner_pane() {
                    self.edit_workbench(owner, |w| w.set_split_fractions(&path, &fractions));
                }
                vec![Effect::Redraw]
            },
        }
    }
}
