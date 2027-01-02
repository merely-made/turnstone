use super::*;

pub fn shared_command_id(action: &Action) -> Option<&'static str> {
    use cambium::catalogue::ids;
    Some(match action {
        #[cfg(feature = "authoring")]
        Action::ClipAndLink => crate::app::notebook::LINK.id,
        #[cfg(feature = "authoring")]
        Action::ClipToNotebook { choose } => crate::app::notebook::operation(*choose).id,
        Action::HistoryMenu(false) => "nav:back-history",
        Action::HistoryMenu(true) => "nav:forward-history",
        Action::CustomizeControls(_) => "ui:customize",
        Action::TabHistory(false) => "tab:back",
        Action::TabHistory(true) => "tab:forward",
        Action::NavBack => ids::NAV_BACK,
        Action::NavForward => ids::NAV_FORWARD,
        Action::Reload => ids::NAV_RELOAD,
        Action::Stop => ids::NAV_STOP,
        Action::FitView => ids::VIEW_FIT,
        Action::FoldSelection => ids::FOLD_SELECTION,
        Action::ExpandFold => ids::FOLD_EXPAND,
        Action::TogglePhysics => ids::PHYSICS_TOGGLE,
        Action::DeleteFocusedNode => ids::NODE_DELETE,
        Action::SaveSession => ids::SESSION_SAVE,
        Action::ResetToSeed => ids::ARRANGEMENT_RESET_TO_SEED,
        Action::SetSeed => ids::ARRANGEMENT_SET_SEED,
        Action::RestoreRecipeSeed => ids::ARRANGEMENT_RESTORE_RECIPE_SEED,
        Action::DismissRetained => ids::ARRANGEMENT_DISMISS_RETAINED,
        Action::ToggleForegroundPin => ids::NODE_FOREGROUND_PIN,
        Action::GrowTiles => ids::TILE_GROW,
        Action::ShrinkTiles => ids::TILE_SHRINK,
        Action::ToggleTerritory => ids::VIEW_TERRITORY,
        Action::BeginRenameSession => "turnstone:begin-rename-session",
        Action::ChooseClipPackageFile => "turnstone:choose-clip-package-file",
        Action::ClearSiteData => "turnstone:clear-site-data",
        Action::CloseActivePane => "turnstone:close-active-pane",
        Action::CloseSession => "turnstone:close-session",
        Action::CloseWorkbenchTile => "turnstone:close-workbench-tile",
        Action::DockActivePane => "turnstone:dock-active-pane",
        Action::DuplicateView => "turnstone:duplicate-view",
        Action::EmptyRecycleBin => "turnstone:empty-recycle-bin",
        Action::ExpandAllFolds => "turnstone:expand-all-folds",
        Action::FloatActivePane => "turnstone:float-active-pane",
        Action::FocusMap => "turnstone:focus-map",
        Action::ForkFocusedNode => "turnstone:fork-focused-node",
        Action::LeavePlace => "turnstone:leave-place",
        Action::MarkFocusedFeedEntryRead => "turnstone:mark-focused-feed-entry-read",
        Action::NewResearchNote => "turnstone:new-research-note",
        Action::NewSession => "turnstone:new-session",
        Action::NewTile => "turnstone:new-tile",
        Action::NewWindow => "turnstone:new-window",
        Action::NextTile => "turnstone:next-tile",
        Action::OpenAlembicWorkshop => "turnstone:open-alembic-workshop",
        Action::OpenAnswers => "turnstone:open-answers",
        Action::OpenInWorkbench => "turnstone:open-in-workbench",
        Action::OpenResearchNote => "turnstone:open-research-note",
        Action::OpenResidentGraphPrompt => "turnstone:open-resident-graph-prompt",
        Action::OpenThemeWorkshop => "turnstone:open-theme-workshop",
        Action::PreviousTile => "turnstone:previous-tile",
        Action::ReconnectPlace => "turnstone:reconnect-place",
        Action::RedoFold => "turnstone:redo-fold",
        Action::RefreshFeeds => "turnstone:refresh-feeds",
        Action::RejoinPlace => "turnstone:rejoin-place",
        Action::ReopenClosedReading => "turnstone:reopen-closed-reading",
        Action::ReseedLayout => "turnstone:reseed-layout",
        Action::ReturnActivePaneToPrimary => "turnstone:return-active-pane-to-primary",
        Action::SearchSavedSources => "turnstone:search-saved-sources",
        Action::ShareSignedClip => "turnstone:share-signed-clip",
        Action::ShareSignedFolder => "turnstone:share-signed-folder",
        Action::ShowPlaceStatus => "turnstone:show-place-status",
        Action::TearOutActivePane => "turnstone:tear-out-active-pane",
        Action::ToggleHeightByDegree => "turnstone:toggle-height-by-degree",
        Action::ToggleIsometric => "turnstone:toggle-isometric",
        Action::ToggleMaximizePane => "turnstone:toggle-maximize-pane",
        Action::ToggleNodeContent => "turnstone:toggle-node-content",
        Action::ToggleSizeByRecency => "turnstone:toggle-size-by-recency",
        Action::UndoFold => "turnstone:undo-fold",
        Action::UnsubscribeFocusedFeed => "turnstone:unsubscribe-focused-feed",
        Action::UseSingleLaw => "turnstone:use-single-law",
        Action::ViewSource => "turnstone:view-source",
        Action::People(PeopleCommand::ShareClip) => "people:share-clip",
        Action::People(PeopleCommand::ShareFolder) => "people:share-folder",
        Action::People(PeopleCommand::ShareInvitation) => "people:share-invitation",
        Action::People(PeopleCommand::JoinGraph) => "people:join-graph",
        Action::People(PeopleCommand::SaveMyCard) => "people:save-my-card",
        Action::People(PeopleCommand::AddCard) => "people:add-card",
        Action::SubscribeFocusedFeed {
            period: servitor::Period::Minute,
        } => "feed:minute",
        Action::SubscribeFocusedFeed {
            period: servitor::Period::Hour,
        } => "feed:hour",
        Action::SubscribeFocusedFeed {
            period: servitor::Period::Day,
        } => "feed:day",
        Action::OrbitBy(-0.15) => "view:orbit-left",
        Action::OrbitBy(0.15) => "view:orbit-right",
        Action::ChooseKnotDocumentFile { read_only: false } => "knot:open",
        Action::ChooseKnotDocumentFile { read_only: true } => "knot:read",
        Action::Collection(crate::app::collections::Command::Ask(
            crate::app::collections::Question::Name,
        )) => "collection:new",
        Action::SetLayoutStrategy(None) => "layout:force-directed",
        Action::SetWorkspaceMap(false) => "workspace:read",
        Action::SetWorkspaceMap(true) => "workspace:show-in-map",
        Action::Network(crate::network::Command::Show) => "network:settings",
        Action::Network(crate::network::Command::Offline(true)) => "network:offline",
        Action::Network(crate::network::Command::Offline(false)) => "network:online",
        Action::FilterLists(crate::filter_lists::Command::Show) => "filter-lists:settings",
        Action::FilterLists(crate::filter_lists::Command::CheckNow) => "filter-lists:check",
        Action::SummonContributedPane { kind, .. }
            if kind.as_str() == crate::personal_meres::PANE_KIND =>
        {
            "pane:personal-meres"
        },
        Action::SummonContributedPane { kind, .. }
            if kind.as_str() == crate::zoom_dial::PANE_KIND =>
        {
            "pane:zoom-dial"
        },
        Action::SummonPane(kind) => match kind.as_str() {
            crate::panes::kind::SETTINGS => ids::PANE_SETTINGS,
            crate::panes::kind::TRAIL => ids::PANE_TRAIL,
            crate::panes::kind::WORKBENCH => ids::PANE_WORKBENCH,
            _ => return None,
        },
        _ => return None,
    })
}

/// Reusable provider choices have parameter keys. Never persist a translated
/// label, transient context row or an index into a plugin's list.
pub fn placement_id(action: &Action) -> Option<String> {
    if let Some(id) = shared_command_id(action) {
        return Some(id.into());
    }
    use crate::action::PageMediaCommand::*;
    use crate::app::collections::{Command as Collection, Question};
    Some(match action {
        Action::OpenDocumentFind => "page:find".into(),
        Action::KeepNode { .. } => "page:keep".into(),
        Action::PageZoomIn { .. } => "page:zoom-in".into(),
        Action::PageZoomOut { .. } => "page:zoom-out".into(),
        Action::PageZoomReset { .. } => "page:zoom-reset".into(),
        Action::PageMedia { command, .. } => match command {
            MarkIn => "media:mark-in",
            MarkOut => "media:mark-out",
            Send => "media:send",
            Cancel => "media:cancel",
        }
        .into(),
        Action::ShowConnection(crate::connection_answer::Command::Ask { .. }) => {
            "connection:show-selected".into()
        },
        Action::FocusCard(crate::focus_card::Command::Peek(_)) => "forme:peek".into(),
        Action::FocusCard(crate::focus_card::Command::EnterLayout(_)) => "forme:enter".into(),
        Action::ComposeFocusedMicronForm => "page:micron-form".into(),
        Action::ComposeFocusedSmolwebSubmission => "page:smolweb-submit".into(),
        Action::ChooseClipExportFile => "clip:export".into(),
        Action::CaptureSourceDocument { .. } => "page:capture".into(),
        Action::OpenSavedSource(_) => "page:saved-source".into(),
        Action::SearchCapturedPages => "page:search-captures".into(),
        Action::Collection(Collection::Ask(Question::Add(_))) => "collection:add".into(),
        Action::Collection(Collection::Ask(Question::Remove(_))) => "collection:remove".into(),
        Action::Collection(Collection::Ask(Question::Rename(_))) => "collection:rename".into(),
        Action::SummonPane(kind) | Action::SummonContributedPane { kind, .. } => {
            format!("pane:{}", kind.as_str())
        },
        Action::SetLayoutStrategy(Some(id)) => format!("layout:strategy-{id}"),
        Action::SetPhysicsOverlay(id, on) => format!("physics:overlay-{id}-{on}"),
        Action::Activity(role, crate::panes::ActivityPlacement::Base) => role.command("open"),
        Action::InvokeNamed(id) if id.starts_with("workflow:") => id.clone(),
        Action::ApplyPhysicsProfile(id) => format!("physics:apply-physics-profile-{id}"),
        Action::SetPhysicsLaw(id) => format!("physics:law-{id}"),
        Action::SetPhysicsMassSource(id) => format!("physics:mass-source-{id}"),
        Action::SetPhysicsKindSource(id) => format!("physics:kind-source-{id}"),
        Action::SetPhysicsDepthSource(id) => format!("physics:depth-source-{id}"),
        Action::SetPhysicsRole(id) => format!("physics:role-{id}"),
        Action::SetPhysicsRoleGroups(id) => format!("physics:role-groups-{id}"),
        Action::SetPhysicsSpeed(id) => format!("physics:speed-{id}"),

        _ => return None,
    })
}
#[test]
fn every_palette_operation_has_a_distinct_placement_key() {
    let mut keys = std::collections::BTreeMap::new();
    for (label, action) in palette_actions() {
        let key = placement_id(&action).unwrap_or_else(|| panic!("No stable command for {label}"));
        assert_eq!(
            keys.insert(key.clone(), label.clone()),
            None,
            "collision on {key} ({label})"
        );
    }
}
