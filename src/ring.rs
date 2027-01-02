use crate::place::catalogue::CatalogueAction as SiteAction;
use servitor::{AuthorityProvider, Cap, Mode, Subject};

use crate::action::Action;
use crate::app::collections::Command as Collect;
use crate::app::sites::Command as Website;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    Navigate,
    Panes,
    Dispatch,
    Session,
    Place,
    Author,
    HostOnly,
}

impl Ring {
    pub fn cap(self) -> Option<Cap> {
        let name = match self {
            Ring::HostOnly => return None,
            other => other.name(),
        };
        Some(Cap::Power(name.to_string()))
    }

    pub fn name(self) -> &'static str {
        match self {
            Ring::Navigate => "navigate",
            Ring::Panes => "panes",
            Ring::Dispatch => "dispatch",
            Ring::Session => "session",
            Ring::Place => "place",
            Ring::Author => "author",
            Ring::HostOnly => "host-only",
        }
    }
}

pub fn ring_of(action: &Action) -> Ring {
    use Action::*;
    if let OpenAddress(address) = action
        && (matches!(crate::retained_clip::request(address), Ok(Some(_)))
            || address.starts_with(crate::resident_graph::ADDRESS_PREFIX))
    {
        return Ring::HostOnly;
    }
    match action {
        OpenAddress(_) | FollowContentLink { .. } | OpenFormAnswer { .. } | OpenSavedSource(_) | Catalogue(SiteAction::OpenDiscoveredSite {..}) | NavBack | NavForward | TabHistory(_) | HistoryTo(_) | Reload | Stop => Ring::Navigate,

        NewWindow
        | TearOutActivePane
        | FloatActivePane
        | DockActivePane
        | ReturnActivePaneToPrimary
        | SummonPane(_)
        | ShowDownloads
        | CloseActivePane
        | OuterWorkspace { .. }
        | SetActivePaneDivider(_)
        | SetSplitRatio { .. }
        | ToggleMaximizePane
        | TogglePaneSection { .. }
        | MovePaneSection { .. }
        | OpenInWorkbench
        | FocusMap
        | Activity(..)
        | SetWorkspaceMap(_)
        | ReadGraphMember(_)
        | NavigateRelationship(_) | RevealRelationship(_)
        | SetPaneBinding(_)
        | SetSettingsPaneRecord(..)
        | RevealGraphMember(_)
        | ToggleToolPane(_)
        | NamedArrangement(_)
        | SetPaneMinimum(_)
        | SetChromeLayout(_)
        | TearOutTile { .. }
        | WorkbenchActivate(_)
        | DuplicateView
        | ViewSource
        | CloseWorkbenchTile
        | ReopenClosedReading
        | NewTile
        | NextTile
        | PreviousTile
        | WorkbenchStackOnto { .. }
        | WorkbenchSplitBeside { .. }
        | WorkbenchSplitOut { .. }
        | WorkbenchSetFractions { .. } => Ring::Panes,

        SetNodeSprite { .. }
        | KeepNode { .. }
        | KeepLink { .. }
        | SetViewerOverride { .. }
        | Site(
            Website::List | Website::Show(_) | Website::OpenWith { .. } | Website::Zoom { .. },
        )
        | ResetToSeed
        | SetSeed
        | RestoreRecipeSeed
        | ToggleForegroundPin
        | DismissRetained
        | GrowTiles
        | ShrinkTiles
        | ToggleTerritory
        | ReseedLayout
        | FoldSelection
        | ExpandFold
        | ExpandAllFolds
        | UndoFold
        | RedoFold
        | FitView
        | SetLayoutStrategy(_)
        | SetPhysicsLaw(_)
        | SetPhysicsOverlay(_, _)
        | SetPhysicsKindSource(_)
        | SetPhysicsMassSource(_)
        | SetPhysicsDepthSource(_)
        | ApplyPhysicsProfile(_)
        | SetPhysicsRole(_)
        | SetPhysicsRoleGroups(_)
        | ApplyPhysicsMix(_)
        | ApplyPhysicsGrouping(_)
        | ApplyPhysicsSchedule(_)
        | UseSingleLaw
        | SetPhysicsSpeed(_)
        | ToggleIsometric
        | OrbitBy(_)
        | TiltBy(_)
        | ToggleHeightByDegree
        | TogglePhysics
        | ToggleSizeByRecency
        | ToggleNodeContent
        | SearchCapturedPages
        | Catalogue(SiteAction::BrowseSites {..})
        | FocusCard(_)
        | ShowConnection(_)
        | Collection(Collect::Ask(_) | Collect::Select { .. })
        | Scope(_)
        | SelectScopeMere(_)
        | Reading(_)
        | OpenDocumentFind
        | CloseDocumentFind
        | EditDocumentFind(_)
        | StepDocumentFind(_)
        | PageZoomIn { .. }
        | PageZoomOut { .. }
        | PageZoomReset { .. }
        | PageZoomSet { .. }
        | OmnibarOpen { .. }
        | OmnibarOpenAt { .. }
        | OmnibarClose
        | OmnibarInsert(_)
        | OmnibarEdit(_)
        | OmnibarMove(_)
        | OmnibarCommit
        | OmnibarCommitRow(_)
        | OmnibarShowAllCommands => Ring::Dispatch,

        SaveSession
        | ForkNode { .. }
        | ForkFocusedNode
        | NewSession
        | SwitchSession(_)
        | CloseSession
        | BeginRenameSession
        | AnswerSheet { .. }
        | RenameSession { .. }
        | DeleteFocusedNode
        | RecoverDeletedNode(_)
        | EmptyRecycleBin
        | RecoverSession(_) => Ring::Session,

        SendPlaceMessage { .. }
        | ShareFocusedNode
        | Catalogue(SiteAction::WithdrawSite {..})
        | Catalogue(SiteAction::ReviewListings {..})
        | ResyncPlace
        | SetPlaceCollection(_) => Ring::Place,

        WriteNote { .. } | EditRelationship(_) | Collection(_) | Site(Website::PutOnMap(_)) => {
            Ring::Author
        },

        KeepSessionVersion(_)
        | InstallDenizen { .. } | ConfirmInstallDenizen | CancelInstallDenizen
        | UninstallDenizen { .. } | GoBackDenizen { .. } | RunDenizen { .. }
        | SetLetInPaused { .. } | UndoLetInChanges { .. }
        | RepeatShellEntry(_) | OpenShellEntryTarget(_)
        | ContentNavigationCommitted { .. } | ContentTitleChanged { .. }
        | ComposeFocusedSmolwebSubmission
        | ComposeFocusedMicronForm
        | BeginSmolwebSubmission { .. }
        | SmolwebSubmissionFile { .. }
        | SubscribeFocusedFeed { .. }
        | UnsubscribeFocusedFeed
        | RefreshFeeds
        | MarkFocusedFeedEntryRead
        | ChooseKnotDocumentFile { .. }
        | ChooseClipPackageFile
        | RetainProducerSelection { .. }
        | ImportClipPackage(_)
        | ChooseClipExportFile
        | ShareSignedClip
        | ShareSignedFolder
        | People(_)
        | ExportClipPackage { .. }
        | OpenAnswers
        | SummonContributedPane { .. }
        | OpenResidentGraphPrompt
        | OpenThemeWorkshop
        | OpenAlembicWorkshop
        | ClearSiteData
        | FilterLists(_)
        | Network(_)
        | OpenRefused(_)
        | LeaveNotShown(_)
        | TryAgain(_)
        | Site(
            Website::NewWindows { .. }
            | Website::Filtering { .. }
            | Website::Forget(_)
            | Website::Profile(_),
        )
        | ChoosePermission { .. }
        | FocusAuthenticationField(_)
        | InsertAuthentication(_)
        | BackspaceAuthentication
        | ToggleAuthenticationMemory
        | SubmitAuthentication { .. }
        | CancelAuthentication { .. }
        | PageMedia { .. }
        | CapturePage { .. }
        | ResearchSearch(..)
        | ResearchStructured(..)
        | SearchSavedSources
        | CaptureSourceDocument { .. }
        | RetrySourceDocumentCapture { .. }
        | CheckKeptSignature { .. }
        | ValidateKeptSource { .. }
        | RevealValidationEvidence { .. }
        | JoinPlace(_)
        | BeginFoundPlace
        | FoundPlace { .. }
        | BeginExportPlaceCard
        | ExportPlaceCard { .. }
        | BeginRefreshPlaceContact
        | RefreshPlaceContact { .. }
        | ReconnectPlaceWithCard { .. }
        | BeginOfferPlacePrekey
        | OfferPlacePrekey { .. }
        | OfferPlacePrekeyForCard { .. }
        | BeginInviteToPlace
        | BeginInviteToPlaceAsReader
        | InviteToPlace { .. }
        | InviteToPlaceWithPrekey { .. }
        | BeginJoinPlaceFile
        | JoinPlaceFile { .. }
        | BeginSendPlaceMessage
        | Catalogue(SiteAction::BeginProtectedSite {..})
        | Catalogue(SiteAction::BeginAdvertiseSite {..})
        | Catalogue(SiteAction::CommitSiteAdvertisement {..})
        | Catalogue(SiteAction::KeepListing(..))
        | RevokePlaceMember { .. }
        | ImportGeminiLogin
        | KeepGeminiLogin { .. }
        | LeavePlace
        | ForgetCommunity(_)
        | ReconnectPlace
        | RejoinPlace
        | ShowPlaceStatus
        | ShowPackStatus
        | ModProject(..)
        | HistoryMenu(_) | CustomizeControls(_) | InvokeNamed(_)
        | RunPackCommand { .. }
        | InstallCommandPack { .. }
        | ReloadCommandPack { .. }
        | UnloadCommandPack { .. }
        | ForgetCommandPack { .. }
        | UpdateCommandPack { .. }
        | GoBackCommandPack { .. }
        | CheckCommandPackUpdates
        | SetUpdatePolicy(_)
        | SetCommandPackLevel { .. }
        | CopyLocalRendezvous
        | CopyText(_)
        | OmnibarToggleKeepRow(_)
        | OmnibarToggleKeepSelected
        | SetAnswerSelection { .. }
        | NewResearchNote | OpenResearchNote
        | ChooseResearchNote { .. } | CommitResearchNote { .. }
        | InspectKeptIdentity { .. }
        | HistoryPage(..)
        | ResearchNoteCreated { .. } => Ring::HostOnly,
        #[cfg(feature = "authoring")]
        ClipAndLink | ClipToNotebook { .. } | ClipDestination { .. } => Ring::HostOnly,
    }
}

pub fn emit_allowed(
    authority: &impl AuthorityProvider,
    subject: Subject,
    action: &Action,
) -> Result<(), String> {
    let ring = ring_of(action);
    let Some(cap) = ring.cap() else {
        let what = match action {
            Action::OpenThemeWorkshop => "personal theme authoring",
            Action::OpenAlembicWorkshop => "retained-passage evidence workshop",
            Action::JoinPlace(_) | Action::JoinPlaceFile { .. } | Action::BeginJoinPlaceFile => {
                "joining a place"
            },
            Action::BeginFoundPlace | Action::FoundPlace { .. } => "founding a place",
            Action::BeginExportPlaceCard | Action::ExportPlaceCard { .. } => {
                "exporting a place card"
            },
            Action::BeginOfferPlacePrekey
            | Action::OfferPlacePrekey { .. }
            | Action::OfferPlacePrekeyForCard { .. } => "offering a place pre-key",
            Action::BeginInviteToPlace
            | Action::BeginInviteToPlaceAsReader
            | Action::InviteToPlace { .. }
            | Action::InviteToPlaceWithPrekey { .. } => "inviting to a place",
            Action::Catalogue(SiteAction::BeginAdvertiseSite { .. })
            | Action::Catalogue(SiteAction::BeginProtectedSite { .. })
            | Action::Catalogue(SiteAction::CommitSiteAdvertisement { .. }) => "advertising a site",
            Action::BeginSendPlaceMessage => "opening the place message prompt",
            Action::RevokePlaceMember { .. } => "revoking a place member",
            Action::LeavePlace => "leaving a place",
            Action::ForgetCommunity(_) => "taking a community off your list",
            Action::ReconnectPlace => "reconnecting a place",
            Action::RejoinPlace => "rejoining a left place",
            Action::ShowPlaceStatus => "inspecting place status",
            Action::CopyLocalRendezvous => "copying the local rendezvous",
            Action::CopyText(_) => "copying to the clipboard",
            Action::SubscribeFocusedFeed { .. }
            | Action::UnsubscribeFocusedFeed
            | Action::RefreshFeeds
            | Action::MarkFocusedFeedEntryRead => "feed subscription management",
            Action::ChooseKnotDocumentFile { .. }
            | Action::OpenAnswers
            | Action::SummonContributedPane { .. } => "local source admission",
            _ => "gate management",
        };
        return Err(format!(
            "{}: {what} is host-only; no grantable capability exists",
            ring.name()
        ));
    };
    if authority.covers(subject, &cap, Mode::Write) {
        Ok(())
    } else {
        Err(format!(
            "{}: not covered by this participant's grant",
            ring.name()
        ))
    }
}

pub const GRANTABLE_RINGS: [Ring; 6] = [
    Ring::Navigate,
    Ring::Panes,
    Ring::Dispatch,
    Ring::Session,
    Ring::Place,
    Ring::Author,
];

pub fn granted_ring_names(authority: &impl AuthorityProvider, subject: Subject) -> Vec<String> {
    GRANTABLE_RINGS
        .iter()
        .filter(|ring| {
            ring.cap()
                .is_some_and(|cap| authority.covers(subject, &cap, Mode::Write))
        })
        .map(|ring| format!("mere:script/actions#{}", ring.name()))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvelopeError {
    Unknown(String),
    Malformed(String),
}

pub fn decode_envelope(name: &str, payload: &str) -> Result<Action, EnvelopeError> {
    fn field(payload: &str, key: &str) -> Result<serde_json::Value, EnvelopeError> {
        let value: serde_json::Value = serde_json::from_str(payload)
            .map_err(|e| EnvelopeError::Malformed(format!("payload: {e}")))?;
        value
            .get(key)
            .cloned()
            .ok_or_else(|| EnvelopeError::Malformed(format!("missing field `{key}`")))
    }
    fn string(payload: &str, key: &str) -> Result<String, EnvelopeError> {
        field(payload, key)?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| EnvelopeError::Malformed(format!("field `{key}`: expected a string")))
    }
    fn float(payload: &str, key: &str) -> Result<f32, EnvelopeError> {
        field(payload, key)?
            .as_f64()
            .map(|f| f as f32)
            .ok_or_else(|| EnvelopeError::Malformed(format!("field `{key}`: expected a number")))
    }
    fn id(payload: &str, key: &str) -> Result<uuid::Uuid, EnvelopeError> {
        string(payload, key)?
            .parse()
            .map_err(|e| EnvelopeError::Malformed(format!("field `{key}`: {e}")))
    }
    fn member(payload: &str) -> Result<uuid::Uuid, EnvelopeError> {
        id(payload, "member")
    }
    fn pages(payload: &str) -> Result<Vec<uuid::Uuid>, EnvelopeError> {
        serde_json::from_value(field(payload, "pages")?)
            .map_err(|e| EnvelopeError::Malformed(format!("field `pages`: {e}")))
    }

    Ok(match name {
        "open-address" => Action::OpenAddress(string(payload, "url")?),
        "nav-back" => Action::NavBack,
        "nav-forward" => Action::NavForward,
        "reload" => Action::Reload,
        "stop" => Action::Stop,
        "new-window" => Action::NewWindow,
        "tear-out-active-pane" => Action::TearOutActivePane,
        "float-active-pane" => Action::FloatActivePane,
        "dock-active-pane" => Action::DockActivePane,
        "return-active-pane-to-primary" => Action::ReturnActivePaneToPrimary,
        "close-active-pane" => Action::CloseActivePane,
        "toggle-maximize-pane" => Action::ToggleMaximizePane,
        "open-in-workbench" => Action::OpenInWorkbench,
        "tear-out-tile" => Action::TearOutTile {
            member: member(payload)?,
        },
        "workbench-activate" => Action::WorkbenchActivate(member(payload)?),
        "duplicate-view" => Action::DuplicateView,
        "view-source" => Action::ViewSource,
        "close-workbench-tile" => Action::CloseWorkbenchTile,
        "reopen-closed-reading" => Action::ReopenClosedReading,
        "new-tile" => Action::NewTile,
        "next-tile" => Action::NextTile,
        "previous-tile" => Action::PreviousTile,
        "reseed-layout" => Action::ReseedLayout,
        "fit-view" => Action::FitView,
        "toggle-isometric" => Action::ToggleIsometric,
        "orbit-by" => Action::OrbitBy(float(payload, "radians")?),
        "tilt-by" => Action::TiltBy(float(payload, "delta")?),
        "toggle-height-by-degree" => Action::ToggleHeightByDegree,
        "toggle-physics" => Action::TogglePhysics,
        "toggle-size-by-recency" => Action::ToggleSizeByRecency,
        "toggle-node-content" => Action::ToggleNodeContent,
        "omnibar-insert" => Action::OmnibarInsert(string(payload, "text")?),
        "omnibar-commit" => Action::OmnibarCommit,
        "omnibar-close" => Action::OmnibarClose,
        "save-session" => Action::SaveSession,
        "fork-node" => Action::ForkNode {
            member: member(payload)?,
        },
        "fork-focused-node" => Action::ForkFocusedNode,
        "new-session" => Action::NewSession,
        "switch-session" => {
            Action::SwitchSession(crate::panes::SessionId::from_uuid(id(payload, "id")?))
        },
        "close-session" => Action::CloseSession,
        "leave-place" => Action::LeavePlace,
        "reconnect-place" => Action::ReconnectPlace,
        "rejoin-place" => Action::RejoinPlace,
        "place-status" => Action::ShowPlaceStatus,
        "delete-focused-node" => Action::DeleteFocusedNode,
        "recover-deleted-node" => Action::RecoverDeletedNode(member(payload)?),
        "empty-recycle-bin" => Action::EmptyRecycleBin,
        "recover-session" => {
            Action::RecoverSession(crate::panes::SessionId::from_uuid(id(payload, "id")?))
        },
        "install-denizen" => Action::InstallDenizen {
            path: string(payload, "path")?,
        },
        "confirm-install-denizen" => Action::ConfirmInstallDenizen,
        "cancel-install-denizen" => Action::CancelInstallDenizen,
        "run-denizen" => Action::RunDenizen {
            member: member(payload)?,
        },
        "new-collection" => Action::Collection(Collect::Create {
            name: string(payload, "name")?,
            pages: pages(payload)?,
        }),
        "add-to-collection" => Action::Collection(Collect::Add {
            collection: id(payload, "collection")?,
            pages: pages(payload)?,
        }),
        "remove-from-collection" => Action::Collection(Collect::Remove {
            collection: id(payload, "collection")?,
            pages: pages(payload)?,
        }),
        "rename-collection" => Action::Collection(Collect::Rename {
            collection: id(payload, "collection")?,
            name: string(payload, "name")?,
        }),
        "select-collection" => Action::Collection(Collect::Select {
            collection: id(payload, "collection")?,
        }),
        other => return Err(EnvelopeError::Unknown(other.to_string())),
    })
}

#[cfg(test)]
#[path = "ring/tests.rs"]
mod tests;
