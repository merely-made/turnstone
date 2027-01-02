use super::Action;
use crate::app::collections::Command as Collect;
use crate::app::sites::Command as Site;
use crate::filter_lists::Command as Lists;
use crate::network::Command as Net;
use crate::place::catalogue::CatalogueAction as SiteAction;
use cambium::EffectClass;

pub(crate) fn command_metadata(action: &Action) -> (EffectClass, bool) {
    let effect = match action {
        #[cfg(feature = "authoring")]
        Action::ClipAndLink | Action::ClipToNotebook { .. } | Action::ClipDestination { .. } => EffectClass::DomainTruth,
        Action::ContentNavigationCommitted { .. }
        | Action::ContentTitleChanged { .. }
        | Action::KeepNode { .. }
        | Action::KeepLink { .. }
        | Action::EditRelationship(..)
        | Action::SetNodeSprite { .. }
        | Action::ResearchNoteCreated { .. }
        | Action::ForkNode { .. }
        | Action::ForkFocusedNode
        | Action::NewSession
        | Action::CloseSession
        | Action::DeleteFocusedNode
        | Action::RecoverDeletedNode(..)
        | Action::EmptyRecycleBin
        | Action::WriteNote { .. }
        | Action::Site(Site::PutOnMap(..))
        | Action::Collection(
            Collect::Create { .. }
            | Collect::Add { .. }
            | Collect::Remove { .. }
            | Collect::Rename { .. },
        )
        | Action::KeepSessionVersion(..)
        | Action::RecoverSession(..) => EffectClass::DomainTruth,
        Action::OpenAddress(..)
        | Action::FollowContentLink { .. }
        | Action::OpenFormAnswer { .. }
        | Action::PageMedia { .. }
        | Action::CapturePage { .. }
        | Action::CaptureSourceDocument { .. }
        | Action::RetrySourceDocumentCapture { .. }
        | Action::CheckKeptSignature { .. }
        | Action::ValidateKeptSource { .. }
        | Action::InspectKeptIdentity { .. }
        | Action::RevealValidationEvidence { .. }
        | Action::OpenSavedSource(..)
        | Action::ChoosePermission { .. }
        | Action::SubmitAuthentication { .. }
        | Action::CancelAuthentication { .. }
        | Action::NavBack
        | Action::NavForward
        | Action::TabHistory(_)
        | Action::HistoryTo(_)
        | Action::Reload
        | Action::Stop
        | Action::SubscribeFocusedFeed { .. }
        | Action::RefreshFeeds
        | Action::SaveSession
        | Action::FoundPlace { .. }
        | Action::ExportPlaceCard { .. }
        | Action::RefreshPlaceContact { .. }
        | Action::ReconnectPlaceWithCard { .. }
        | Action::OfferPlacePrekey { .. }
        | Action::OfferPlacePrekeyForCard { .. }
        | Action::InviteToPlace { .. }
        | Action::InviteToPlaceWithPrekey { .. }
        | Action::RevokePlaceMember { .. }
        | Action::ImportGeminiLogin
        | Action::KeepGeminiLogin { .. }
        | Action::Site(Site::Forget(..) | Site::Profile(..))
        | Action::ClearSiteData
        | Action::FilterLists(
            Lists::Use { .. }
            | Lists::UseKind { .. }
            | Lists::Add { .. }
            | Lists::Remove(..)
            | Lists::Update(..)
            | Lists::CheckNow,
        )
        | Action::Network(
            Net::Offline(..)
            | Net::Proxy(..)
            | Net::Fixed(..)
            | Net::Script(..)
            | Net::ScriptOrDirect(..)
            | Net::Names(..)
            | Net::NameService(..)
            | Net::NamesOrSystem(..),
        )
        | Action::OpenRefused(..)
        | Action::LeaveNotShown(..)
        | Action::TryAgain(..)
        | Action::JoinPlaceFile { .. }
        | Action::JoinPlace(..)
        | Action::LeavePlace
        | Action::ForgetCommunity(_)
        | Action::ReconnectPlace
        | Action::RejoinPlace
        | Action::CopyLocalRendezvous
        | Action::CopyText(..)
        | Action::SendPlaceMessage { .. }
        | Action::ShareFocusedNode
        | Action::Catalogue(SiteAction::CommitSiteAdvertisement { .. })
        | Action::Catalogue(SiteAction::WithdrawSite { .. })
        | Action::Catalogue(SiteAction::ReviewListings { .. })
        | Action::Catalogue(SiteAction::KeepListing(..))
        | Action::Catalogue(SiteAction::OpenDiscoveredSite { .. })
        | Action::ResyncPlace
        | Action::ToggleNodeContent
        | Action::RepeatShellEntry(..)
        | Action::OpenShellEntryTarget(..)
        | Action::OpenAnswers
        | Action::NewResearchNote
        | Action::OpenResearchNote
        | Action::ChooseResearchNote { .. }
        | Action::CommitResearchNote { .. }
        | Action::ChooseKnotDocumentFile { .. }
        | Action::ChooseClipPackageFile
        | Action::RetainProducerSelection { .. }
        | Action::ImportClipPackage(..)
        | Action::ChooseClipExportFile
        | Action::ShareSignedClip
        | Action::ShareSignedFolder
        | Action::People(_)
        | Action::ExportClipPackage { .. }
        | Action::InstallDenizen { .. }
        | Action::ConfirmInstallDenizen
        | Action::UninstallDenizen { .. }
        | Action::GoBackDenizen { .. }
        | Action::SetLetInPaused { .. }
        | Action::UndoLetInChanges { .. }
        | Action::RunDenizen { .. } => EffectClass::ExternalEffect,
        Action::OpenThemeWorkshop
        | Action::OpenAlembicWorkshop
        | Action::ComposeFocusedSmolwebSubmission
        | Action::ComposeFocusedMicronForm
        | Action::BeginSmolwebSubmission { .. }
        | Action::SmolwebSubmissionFile { .. }
        | Action::OpenDocumentFind
        | Action::CloseDocumentFind
        | Action::EditDocumentFind(..)
        | Action::StepDocumentFind(..)
        | Action::PageZoomIn { .. }
        | Action::PageZoomOut { .. }
        | Action::PageZoomReset { .. }
        | Action::PageZoomSet { .. }
        | Action::ResearchSearch(..)
        | Action::ResearchStructured(..)
        | Action::SearchSavedSources
        | Action::FocusAuthenticationField(..)
        | Action::InsertAuthentication(..)
        | Action::BackspaceAuthentication
        | Action::ToggleAuthenticationMemory
        | Action::UnsubscribeFocusedFeed
        | Action::MarkFocusedFeedEntryRead
        | Action::NewWindow
        | Action::TearOutActivePane
        | Action::FloatActivePane
        | Action::DockActivePane
        | Action::ReturnActivePaneToPrimary
        | Action::SetViewerOverride { .. }
        | Action::Site(Site::List | Site::Show(..) | Site::OpenWith { .. } | Site::Zoom { .. })
        | Action::Site(Site::NewWindows { .. } | Site::Filtering { .. })
        | Action::FilterLists(Lists::Show)
        | Action::Network(Net::Show)
        | Action::ReseedLayout
        | Action::ResetToSeed
        | Action::SetSeed
        | Action::RestoreRecipeSeed
        | Action::ToggleForegroundPin
        | Action::DismissRetained
        | Action::GrowTiles
        | Action::ShrinkTiles
        | Action::FoldSelection
        | Action::ExpandFold
        | Action::ExpandAllFolds
        | Action::UndoFold
        | Action::RedoFold
        | Action::FitView
        | Action::SetLayoutStrategy(..)
        | Action::SetPhysicsLaw(..)
        | Action::SetPhysicsOverlay(..)
        | Action::SetPhysicsKindSource(..)
        | Action::SetPhysicsMassSource(..)
        | Action::SetPhysicsDepthSource(..)
        | Action::ApplyPhysicsProfile(..)
        | Action::SetPhysicsRole(..)
        | Action::SetPhysicsRoleGroups(..)
        | Action::ApplyPhysicsMix(..)
        | Action::ApplyPhysicsGrouping(..)
        | Action::ApplyPhysicsSchedule(..)
        | Action::UseSingleLaw
        | Action::SetPhysicsSpeed(..)
        | Action::ToggleTerritory
        | Action::ToggleIsometric
        | Action::OrbitBy(..)
        | Action::TiltBy(..)
        | Action::ToggleHeightByDegree
        | Action::TogglePhysics
        | Action::ToggleSizeByRecency
        | Action::BeginFoundPlace
        | Action::BeginExportPlaceCard
        | Action::BeginRefreshPlaceContact
        | Action::BeginOfferPlacePrekey
        | Action::BeginInviteToPlace
        | Action::BeginInviteToPlaceAsReader
        | Action::BeginJoinPlaceFile
        | Action::BeginSendPlaceMessage
        | Action::ShowPlaceStatus
        | Action::ShowPackStatus
        | Action::ModProject(..)
        | Action::HistoryMenu(_) | Action::CustomizeControls(_) | Action::InvokeNamed(_)
        | Action::RunPackCommand { .. }
        | Action::InstallCommandPack { .. }
        | Action::ReloadCommandPack { .. }
        | Action::UnloadCommandPack { .. }
        | Action::ForgetCommandPack { .. }
        | Action::UpdateCommandPack { .. }
        | Action::GoBackCommandPack { .. }
        | Action::CheckCommandPackUpdates
        | Action::SetUpdatePolicy(_)
        | Action::SetCommandPackLevel { .. }
        | Action::SetPlaceCollection(..)
        | Action::SearchCapturedPages
        | Action::Catalogue(SiteAction::BeginProtectedSite { .. })
        | Action::Catalogue(SiteAction::BeginAdvertiseSite { .. })
        | Action::Catalogue(SiteAction::BrowseSites { .. })
        | Action::OmnibarOpen { .. }
        | Action::OmnibarOpenAt { .. }
        | Action::OmnibarClose
        | Action::OmnibarInsert(..)
        | Action::OmnibarEdit(..)
        | Action::OmnibarMove(..)
        | Action::OmnibarCommit
        | Action::OmnibarCommitRow(..)
        | Action::OmnibarShowAllCommands
        | Action::OmnibarToggleKeepRow(..)
        | Action::OmnibarToggleKeepSelected
        | Action::SummonPane(..)
        | Action::ShowDownloads
        | Action::SetAnswerSelection { .. }
        | Action::SummonContributedPane { .. }
        | Action::OpenResidentGraphPrompt
        | Action::CloseActivePane
        | Action::OuterWorkspace { .. }
        | Action::SetActivePaneDivider(..)
        | Action::SetSplitRatio { .. }
        | Action::ToggleMaximizePane
        | Action::TogglePaneSection { .. }
        | Action::MovePaneSection { .. }
        | Action::OpenInWorkbench
        | Action::FocusMap
        | Action::Activity(..)
        | Action::SetWorkspaceMap(..)
        | Action::ReadGraphMember(..)
        | Action::NavigateRelationship(..)
        | Action::RevealRelationship(..)
        | Action::SetPaneBinding(..)
        | Action::SetSettingsPaneRecord(..)
        | Action::RevealGraphMember(..)
        | Action::ToggleToolPane(..)
        | Action::NamedArrangement(..)
        | Action::SetPaneMinimum(..)
        | Action::SetChromeLayout(..)
        | Action::TearOutTile { .. }
        | Action::SwitchSession(..)
        | Action::BeginRenameSession
        | Action::AnswerSheet { .. }
        | Action::RenameSession { .. }
        | Action::CancelInstallDenizen
        | Action::FocusCard(..)
        | Action::ShowConnection(..)
        | Action::Collection(Collect::Ask(..) | Collect::Select { .. })
        | Action::Scope(..)
        | Action::SelectScopeMere(..)
        | Action::Reading(..)
        | Action::WorkbenchActivate(..)
        | Action::DuplicateView
        | Action::ViewSource
        | Action::CloseWorkbenchTile
        | Action::ReopenClosedReading
        | Action::NewTile
        | Action::HistoryPage(..)
        | Action::NextTile
        | Action::PreviousTile
        | Action::WorkbenchStackOnto { .. }
        | Action::WorkbenchSplitBeside { .. }
        | Action::WorkbenchSplitOut { .. }
        | Action::WorkbenchSetFractions { .. } => EffectClass::Curation,
    };
    let destructive = matches!(
        action,
        Action::DeleteFocusedNode
            | Action::EmptyRecycleBin
            | Action::ClearSiteData
            | Action::Site(Site::Forget(..))
            | Action::CloseSession
    );
    (effect, destructive)
}
