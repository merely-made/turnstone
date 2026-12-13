// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0
use super::*;
/// Typed app intent consumed by [`crate::app::update`] after shell or automation input.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Reading(crate::reading_view::ReadAction),
    /// Edit authored themes in the shared native workshop.
    OpenThemeWorkshop,
    /// Open Alembic's shared evidence-brief workshop.
    OpenAlembicWorkshop,
    OpenAddress(String),
    /// A user-activated content link, with its originating surface.
    FollowContentLink {
        source: uuid::Uuid,
        url: String,
        new_surface: bool,
    },
    OpenResidentGraphPrompt,
    /// Open the submission composer for the focused Titan or Spartan address.
    ComposeFocusedSmolwebSubmission,
    /// Open the focused Micron page's explicit form editor, if it has one.
    ComposeFocusedMicronForm,
    /// Begin a submission from a typed document interaction or explicit target.
    BeginSmolwebSubmission {
        source: Option<uuid::Uuid>,
        target: String,
    },
    /// Replace the composer's body with bytes read from a dropped file.
    SmolwebSubmissionFile {
        name: String,
        bytes: Vec<u8>,
        suggested_mime: String,
    },
    /// Append a top-level navigation to the existing member's lineage.
    ContentNavigationCommitted {
        member: uuid::Uuid,
        url: String,
    },
    /// The active document supplied a title for its existing graph member.
    ContentTitleChanged {
        member: uuid::Uuid,
        title: String,
    },
    /// Capture the focused live document and open its retained find field.
    OpenDocumentFind,
    CloseDocumentFind,
    /// The find field's edited input, text and caret: the one edit the
    /// field's shared key map reports.
    EditDocumentFind(cambium::TextInput),
    StepDocumentFind(DocumentFindDirection),
    /// Increase document zoom for the member captured by the palette or under the pointer.
    PageZoomIn {
        member: uuid::Uuid,
    },
    /// Step one member's requested page zoom a rung down.
    PageZoomOut {
        member: uuid::Uuid,
    },
    /// Return one member to the default page scale.
    PageZoomReset {
        member: uuid::Uuid,
    },
    /// Capture this exact live page member. The target is resolved when the
    /// action is offered so a later focus change cannot redirect completion.
    PageMedia {
        member: uuid::Uuid,
        command: PageMediaCommand,
    },
    CapturePage {
        member: uuid::Uuid,
    },
    /// Explicitly preserve the current fetched HTML source and its Fleece
    /// annotation. This does not inspect a rendered surface or recall text.
    CaptureSourceDocument {
        target: crate::source_capture::SourceCaptureTarget,
    },
    /// Retry the same explicit request; never recapture a replacement response.
    RetrySourceDocumentCapture {
        request: uuid::Uuid,
    },
    CheckKeptSignature {
        pane: crate::panes::PaneId,
        target: crate::kept_signature::Target,
        choice: crate::kept_signature::Choice,
    },
    ValidateKeptSource {
        pane: crate::panes::PaneId,
        source: crate::saved_sources::KeptSource,
        shapes: crate::swatch_pane::validation::Shapes,
    },
    /// Inspect identifiers asserted by one exact kept source capture.
    InspectKeptIdentity {
        pane: crate::panes::PaneId,
        source: crate::saved_sources::KeptSource,
        keep_documents: bool,
    },
    RevealValidationEvidence {
        pane: crate::panes::PaneId,
        target: crate::swatch_pane::validation::EvidenceTarget,
    },
    /// Search the current session's explicitly attached saved evidence.
    SearchSavedSources,
    ResearchSearch(ResearchSearchAction),
    ResearchStructured(ResearchStructuredAction),
    /// Read immutable source text at an optional exact Unicode passage.
    OpenSavedSource(crate::saved_sources::Target),
    ChoosePermission {
        request: crate::user_agent_decision::UserAgentRequestKey,
        choice: crate::user_agent_decision::PermissionChoice,
    },
    /// A person acting on an Ask (synthesis D35).
    Ask(crate::ask::AskAction),
    FocusAuthenticationField(crate::user_agent_decision::AuthenticationField),
    InsertAuthentication(String),
    BackspaceAuthentication,
    ToggleAuthenticationMemory,
    SubmitAuthentication {
        request: crate::user_agent_decision::UserAgentRequestKey,
    },
    CancelAuthentication {
        request: crate::user_agent_decision::UserAgentRequestKey,
    },
    /// Step the focused node back through its own content lineage. No-op at
    /// that node's oldest entry.
    Scope(crate::scope_navigation::ScopeCommand),
    FocusCard(crate::focus_card::Command),
    SelectScopeMere(crate::panes::SessionId),
    NavBack,
    /// Step the focused node forward through its own content lineage.
    NavForward,
    /// Reload the focused node: refetch its enrichment, and respawn its live
    /// content session when it has one.
    Reload,
    /// Stop the focused node's active page request or hosted navigation.
    Stop,
    /// Keep the member captured when the control was offered, even if focus has moved.
    KeepNode {
        member: uuid::Uuid,
    },
    /// Add a link's page to Map as a kept node off `source`, opening nothing
    /// (D30).
    KeepLink {
        source: uuid::Uuid,
        url: String,
    },
    /// Put text on the system clipboard.
    CopyText(String),
    /// Keep the focused node as a feed source and refresh it on this cadence.
    /// The first refresh is immediate; later refreshes use the host clock.
    SubscribeFocusedFeed {
        period: servitor::Period,
    },
    /// Stop scheduled refreshes for the focused source. The node remains kept.
    UnsubscribeFocusedFeed,
    /// Refresh every subscribed source now, subject to the in-flight gate.
    RefreshFeeds,
    /// Clear the unread marker from the focused feed entry.
    MarkFocusedFeedEntryRead,
    /// Use the shell-decoded PNG data URI as the sprite face. The face-normalized
    /// hull sets its collider when it has at least three points, otherwise the silhouette applies.
    SetNodeSprite {
        member: uuid::Uuid,
        data_uri: String,
        hull: Vec<(f32, f32)>,
    },
    /// Open the shared graph in a window with its own camera and pane tree.
    NewWindow,
    /// Move the active leaf and its live runner to the newest lens window, opening one if needed.
    TearOutActivePane,
    /// Move the active tiled pane into its space's floating layer. Its
    /// `PaneId` and retained runner remain unchanged.
    FloatActivePane,
    /// Dock the active floating pane beside a tiled peer in its current space.
    DockActivePane,
    /// Move the active floating pane from a lens back to the primary window,
    /// retaining it as a float there.
    ReturnActivePaneToPrimary,
    /// Persist the engine override in the browser sidecar and reopen live content.
    /// Use `None` to resume automatic routing.
    SetViewerOverride {
        member: uuid::Uuid,
        viewer: Option<String>,
    },
    /// Change just this origin's default; an explicit page choice still wins.
    SetOriginViewer {
        member: uuid::Uuid,
        origin: String,
        viewer: Option<String>,
    },
    /// Re-seed the canvas layout and replay the settle.
    ReseedLayout,
    /// Shared graph grammar commands, applied to the owning Orrery pane.
    ResetToSeed,
    SetSeed,
    RestoreRecipeSeed,
    ToggleForegroundPin,
    DismissRetained,
    GrowTiles,
    ShrinkTiles,
    /// Toggle the owning Map's categorical ground; leaves graph data and arrangement intact.
    ToggleTerritory,
    /// Native view curation; never changes graph truth or source positions.
    FoldSelection,
    ExpandFold,
    ExpandAllFolds,
    UndoFold,
    RedoFold,
    /// Frame the current content bounds in the canvas camera.
    FitView,
    /// Select an analytic layout by ID, or use `None` for force-directed layout.
    SetLayoutStrategy(Option<&'static str>),
    /// Switch the physics law the graph moves under, by catalog id
    /// (`cartography::canvas::PhysicsLaw::id`). (Physics catalog — P2.)
    SetPhysicsLaw(&'static str),
    /// Turn one physics overlay on or off, by catalog id.
    SetPhysicsOverlay(&'static str, bool),
    /// Where the Kinds law reads a node's kind from, by catalog id.
    SetPhysicsKindSource(&'static str),
    /// Where Orbit's masses and the hub overlays' weights come from.
    SetPhysicsMassSource(&'static str),
    /// Where the Depth overlay reads a node's depth from.
    SetPhysicsDepthSource(&'static str),
    /// Apply a named physics profile (a law plus overlays), by id.
    ApplyPhysicsProfile(&'static str),
    /// The role every item takes unless a group or the item says otherwise,
    /// by `cartography::canvas::Role::id`.
    SetPhysicsRole(&'static str),
    /// Which groups channel role overrides read, by kind-source id.
    SetPhysicsRoleGroups(&'static str),
    /// Replace the law with one bounded two-law force mix.
    ApplyPhysicsMix(cartography::canvas::physics_controls::TwoLawMix),
    /// Replace the law with one bounded grouped composition.
    ApplyPhysicsGrouping(cartography::canvas::physics_controls::TwoLawGrouping),
    /// Replace the law with a two-stage schedule and start it.
    ApplyPhysicsSchedule(cartography::canvas::physics_controls::TwoStageSchedule),
    /// Return from a composition to the single law the canvas is running.
    UseSingleLaw,
    /// Run the simulation at a speed preset, by `SPEED_PRESETS` id.
    SetPhysicsSpeed(&'static str),
    /// Toggle the isometric (2.5D foreshortened) view.
    ToggleIsometric,
    /// Orbit the view (yaw) by radians.
    OrbitBy(f32),
    /// Tilt the view (vertical foreshorten) by a delta.
    TiltBy(f32),
    /// Toggle height-by-degree (hubs float above the ground plane).
    ToggleHeightByDegree,
    /// Pause or resume layout physics independently of the selected arrangement.
    TogglePhysics,
    /// Toggle sizing nodes by age, with the newest content largest.
    ToggleSizeByRecency,
    /// Persist the session now (close path; enrichment saves ride effects).
    SaveSession,
    /// Prompt for a place name in the omnibar.
    BeginFoundPlace,
    /// Found a new place in this session and open it listen-only.
    FoundPlace {
        name: String,
    },
    /// Prompt for the path a place card is written to.
    BeginExportPlaceCard,
    /// Write this place's card: binding, founder root, current rendezvous.
    /// Carries no authority and no key material.
    ExportPlaceCard {
        path: String,
    },
    /// Refresh only contact hints from a card for the already joined place.
    BeginRefreshPlaceContact,
    RefreshPlaceContact {
        path: String,
    },
    ReconnectPlaceWithCard {
        session: crate::panes::SessionId,
        generation: u64,
        card: Box<crate::place::PlaceCardV1>,
    },
    /// Prompt for the card path a pre-key is offered against.
    BeginOfferPlacePrekey,
    /// Publish this profile's group identity for the card's Moot.
    OfferPlacePrekey {
        path: String,
    },
    /// The card read back by the shell, with the offer's output path.
    OfferPlacePrekeyForCard {
        card: Box<crate::place::PlaceCardV1>,
        out: String,
    },
    /// Prompt for the pre-key offer an invitation answers.
    BeginInviteToPlace,
    /// The same prompt, for an invitation that admits a reader.
    BeginInviteToPlaceAsReader,
    /// Admit one offered pre-key's root and author its invitation.
    InviteToPlace {
        path: String,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    },
    /// The offer read back by the shell, with the invitation's output path.
    InviteToPlaceWithPrekey {
        prekey: Vec<u8>,
        out: String,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    },
    /// Remove one member from the open place and revoke its grants.
    RevokePlaceMember {
        member: [u8; 32],
    },
    /// Prompt for the invitation file to join through.
    BeginJoinPlaceFile,
    /// Read and validate one invitation file, then join through it.
    JoinPlaceFile {
        path: String,
    },
    /// Prompt for a message body on the active place's default channel.
    BeginSendPlaceMessage,
    /// Check the invitation before creating durable state or opening the place.
    /// The envelope itself grants no authority.
    JoinPlace(Box<crate::place::invite::PlaceInviteV1>),
    /// Leave the active place locally, detaching its binding while preserving
    /// retained stores and shared membership records.
    LeavePlace,
    /// Dial saved contact hints for the currently admitted place.
    ReconnectPlace,
    /// Reconnect a locally left place, clearing its left mark. Valid only
    /// from `PlaceState::Left`.
    RejoinPlace,
    /// Run a command pack's command (command packs CP4). Its requests lower
    /// through this same spine, each checked against the pack's grants.
    RunPackCommand {
        id: String,
    },
    /// Install the command pack at `path`, in dev mode when `dev` is set.
    InstallCommandPack {
        path: String,
        dev: bool,
    },
    ReloadCommandPack {
        id: String,
    },
    UnloadCommandPack {
        id: String,
    },
    /// Move a command pack to the stated admission level.
    SetCommandPackLevel {
        id: String,
        dev: bool,
    },
    /// Show recent command pack refusals and failed reloads.
    ShowPackStatus,
    /// One step of a Wasm mod project (mod projects MP5).
    ModProject(ModProjectAction),
    /// Copy this bind's complete rendezvous tickets to the system clipboard.
    CopyLocalRendezvous,
    /// Send one message to a channel of the active place.
    SendPlaceMessage {
        channel: String,
        body: String,
    },
    /// Share the focused node's address into the place's shared graph.
    ShareFocusedNode,
    Catalogue(crate::place::catalogue::CatalogueAction),
    /// Re-fold the active place's projections from what its lanes have drained
    /// in. Cheap and idempotent; it authors nothing.
    ResyncPlace,
    /// Search a pinned collection; `None` searches all effective contributions.
    SetPlaceCollection(Option<crate::place::PlaceCollectionVersion>),
    /// Open the local captured-page search field for the active place.
    SearchCapturedPages,
    /// Open the Omnibar on the search the pane in focus, or the pane it
    /// follows, publishes (D60). Its palette row is worded by that pane.
    SearchPane,
    /// Open or close the focused node's document session through its content port.
    ToggleNodeContent,
    /// Summon the omnibar (`command` pre-seeds the `>` actions lane).
    OmnibarOpen {
        command: bool,
    },
    /// Open the command set as a small palette at a pointer position in
    /// window pixels. A link hit carries its source page and resolved address.
    OmnibarOpenAt {
        at: (f32, f32),
        link: Option<(uuid::Uuid, String)>,
    },
    /// Dismiss the omnibar without committing.
    OmnibarClose,
    /// Insert one typed character at the caret.
    OmnibarChar(char),
    /// Insert a string at the caret (an IME commit; later, paste).
    OmnibarInsert(String),
    /// Delete the character before the caret.
    OmnibarBackspace,
    /// Delete the character after the caret.
    OmnibarDelete,
    /// Move the caret within the omnibar text.
    OmnibarCaret(CaretMove),
    /// Move the suggestion highlight by a delta (wraps at the ends).
    OmnibarMove(i32),
    /// Commit the highlighted suggestion (or literal-go on address-shaped
    /// text with nothing highlighted).
    OmnibarCommit,
    /// Select the clicked suggestion and commit it.
    OmnibarCommitRow(usize),
    /// Expand the bare `>` lane to the whole catalog ("All commands…").
    OmnibarShowAllCommands,
    /// Keep or drop the command at the given suggestion index.
    OmnibarToggleKeepRow(usize),
    /// Keep or drop the command on the highlighted row (Ctrl+D).
    OmnibarToggleKeepSelected,
    /// Repeat one intentional shell interaction from the bounded local
    /// transcript, preserving its captured pane context.
    RepeatShellEntry(crate::shell_services::ShellEntryId),
    /// Reopen the target captured by a transcript entry through the focused-context router.
    OpenShellEntryTarget(crate::shell_services::ShellEntryId),
    /// Split the active pane to open the requested pane beside it.
    SummonPane(PaneKindId),
    /// Overview with its Downloads section in view (`Ctrl+J`, D15).
    ShowDownloads,
    /// Overview with its Recent section in view, beside this node's history
    /// and Removed (`Ctrl+H`, D47).
    ShowHistory,
    /// Ask over this browsing session through the resident inference route.
    OpenAnswers,
    NewResearchNote,
    OpenResearchNote,
    ChooseResearchNote {
        choice: crate::app::research_note_arms::NoteChoice,
    },
    CommitResearchNote {
        choice: crate::app::research_note_arms::NoteChoice,
    },
    ResearchNoteCreated {
        generation: uuid::Uuid,
        address: String,
    },
    SetAnswerSelection {
        generation: uuid::Uuid,
        expected: crate::inference_surface::AnswerSourceV2,
        chosen: Vec<crate::research::Target>,
    },
    /// Ask the platform shell to choose a local Knot document. The resulting
    /// path becomes a contributed source only after the user chooses it.
    ChooseKnotDocumentFile {
        read_only: bool,
    },
    /// Explicit file selection for retained content in the current mere.
    ChooseClipPackageFile,
    RetainProducerSelection {
        choice: crate::app::research_note_arms::NoteChoice,
        selection: crate::producer_retention::ProducerSelection,
    },
    ImportClipPackage(std::path::PathBuf),
    ChooseClipExportFile,
    ExportClipPackage {
        clip: eidetic::ManifestId,
        path: std::path::PathBuf,
        replace: bool,
    },
    /// Open the provider pane beside the active pane, retaining the caller's exact source.
    /// The renderer checks provider admission.
    SummonContributedPane {
        kind: PaneKindId,
        source: PaneSource,
    },
    /// Close the active pane, collapsing its split back into its sibling.
    CloseActivePane,
    /// Shared outer-frame intent; exact window and pane identity.
    OuterWorkspace {
        space: SpaceRef,
        event: workbench::WorkspaceEvent,
    },
    /// Set the divider ratio of the active pane's split (drag the seam). Clamped
    /// by the geometry walker so neither side collapses.
    SetActivePaneDivider(f32),
    /// Reweight the split at this path in the named window. Save on drag release.
    SetSplitRatio {
        space: SpaceRef,
        path: Vec<crate::panes::SplitChoice>,
        ratio: f32,
    },
    /// Toggle the active pane between its split and the full pane area.
    ToggleMaximizePane,
    /// Toggle a provider section on the pane's leaf. It persists and moves with the pane.
    TogglePaneSection {
        pane: crate::panes::PaneId,
        section: String,
    },
    /// Move a section up or down one slot, stopping at either end of the pane's stack.
    MovePaneSection {
        pane: crate::panes::PaneId,
        section: String,
        delta: i32,
    },
    /// Open the focused node as a tile, opening its Workbench and content session as needed.
    OpenInWorkbench,
    /// Primary reading and graph views keep the same document identity.
    SetWorkspaceMap(bool),
    ReadGraphMember(uuid::Uuid),
    NavigateRelationship(crate::relationship_navigation::RelationshipTarget),
    RevealRelationship(crate::relationship_navigation::RelationshipTarget),
    EditRelationship(crate::relationship_navigation::RelationshipEdit),
    SetPaneBinding(crate::pane_binding::BindingIntent),
    SetSettingsPaneRecord(crate::action::SettingsPaneRecordIntent),
    /// Reveal an existing graph member without changing its reading arrangement.
    RevealGraphMember(uuid::Uuid),
    /// Hide retains the pane in an inactive stack; show restores its split.
    ToggleToolPane(PaneKindId),
    SetChromeLayout(crate::chrome_layout::ChromeLayout),
    /// Move the workbench tile to a pinned `PaneContent::Tile` in a lens window.
    TearOutTile {
        member: uuid::Uuid,
    },
    /// Copy the connected component into a new session and graph. Preserve its facets,
    /// record the source in `picked_from`, and give each copy `CopiedFrom` provenance.
    ForkNode {
        member: uuid::Uuid,
    },
    /// Fork the focused node's component from the palette or keyboard.
    ForkFocusedNode,
    /// Save the current session and open a new empty graph under `sessions/<id>/`.
    NewSession,
    /// Switch to the session selected by ID in the omnibar.
    SwitchSession(crate::panes::SessionId),
    /// Close the current session: trash its directory + manifest, then switch
    /// to the most-recent remaining session (minting one if it was the last).
    CloseSession,
    /// Open the omnibar with the current session's label ready to edit.
    BeginRenameSession,
    /// Set a session's display name (the rename mode's commit). An empty name
    /// clears it back to the derived/uuid label.
    RenameSession {
        id: crate::panes::SessionId,
        name: String,
    },
    /// Move the focused node to Overview's Removed section and close its content and tiles.
    /// It can be restored until its staged record is permanently forgotten.
    DeleteFocusedNode,
    /// Restore a staged node with its original member ID, title and tags.
    RecoverDeletedNode(uuid::Uuid),
    /// Permanently forget every staged node.
    EmptyRecycleBin,
    /// Read the Lua pack, derive its content subject, and present its grants for review.
    InstallDenizen {
        path: String,
    },
    /// After review, mint the participant and binding facets, project its grants through
    /// the servitor gate, and register its Run command.
    ConfirmInstallDenizen,
    /// Discard the staged install; nothing was minted.
    CancelInstallDenizen,
    /// Revoke the participant's grants and downstream delegations. Remove its binding
    /// and runtime entry while preserving its node and world.
    UninstallDenizen {
        member: uuid::Uuid,
    },
    /// Run the scenario in Piccolo under a step budget. Attribute emitted actions to the participant.
    RunDenizen {
        member: uuid::Uuid,
    },
    /// Write the note at this URL, creating its node if needed. Requires an explicit `Author` grant.
    WriteNote {
        url: String,
        body: String,
    },
    /// Restore a session from Overview’s Removed sessions list and switch to it.
    /// The directory moved to `.trash/` intact, so it keeps its identity.
    RecoverSession(crate::panes::SessionId),
    /// Make `member`'s tab the active (visible) one in its workbench cell.
    WorkbenchActivate(uuid::Uuid),
    /// Close the focused node's workbench tile (its cell collapses when
    /// emptied). A no-op when the focused node has no tile.
    CloseWorkbenchTile,
    ReopenClosedReading,
    /// Open the Omnibar for an address that gets its own tile.
    NewTile,
    /// Activate the next or previous open tile in layout order, wrapping.
    NextTile,
    PreviousTile,
    /// Move the dragged tab into the cell holding the target.
    WorkbenchStackOnto {
        dragged: uuid::Uuid,
        target: uuid::Uuid,
    },
    /// Move the dragged tab to a new cell on the specified side of the target.
    WorkbenchSplitBeside {
        dragged: uuid::Uuid,
        target: uuid::Uuid,
        axis: WbAxis,
        after: bool,
    },
    /// Split the dragged tab onto the specified edge of its own cell.
    WorkbenchSplitOut {
        dragged: uuid::Uuid,
        axis: WbAxis,
        after: bool,
    },
    /// Resize the workbench split during the drag and save on release.
    WorkbenchSetFractions {
        path: Vec<usize>,
        fractions: Vec<f32>,
    },
}
