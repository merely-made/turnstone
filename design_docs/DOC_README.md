# Turnstone design documents

uxtree P2 (2026-11-17): the canvas carries each described member UUID through `ProducerNode` as a `sceno::SourceRef` and preserves the existing described key. All 13 canvas reader tests and the wasm library check passed using published Graphshell main `7c40580e`. The original source control caught a missing canvas reference. The owning plan and archived receipt are in `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-11-11_uxtree_spine_plan.md`. Raw logs and the generated lock are under `Code/testing/graphshell/uxtree-p2/`. Browser execution and human accessibility acceptance remain separate gates.

Sky source home (2026-11-04): Turnstone embeds `cleromancy-sky` at `3e97e1375723a16f1877bc7a9ee136800d09de5e`, the shared library adopted from its named-zone timeline and receipt code. Pane controls, navigation, retained source/admission and UI remain here. The owning consolidation and receiving gates are in `cleromancy/design_docs/2026-10-18_duplication_reduction_plan.md`, section "Turquet and shared daily sky". Existing V1 receipt fixtures retain their 0.13 engine identity; newly calculated receipts identify the imported 0.17 engine. Current software checks do not renew the archived headed Sky acceptance.

Supplier cutover (2026-11-03): Turnstone uses the extracted Distillery/ESP
supplier and Dramatis custody clients. Door contracts come directly from
Armillary's Ostiary; graph retention calls `pandect::furnace`. The canonical
scope and exact consumer receipts are in
`mere/design_docs/mere_docs/implementation_strategy/2026-10-31_distillery_extraction_plan.md`.
Locked native compilation qualifies this intake; previous headed and physical
receipts retain their original source cohorts.

Model-free retained research (2026-11-01): M1–M5, including bounded storage
reads, are complete for the recorded Linux cohort (Turnstone `554f323f`).
The canonical plan and receipt are in
`eidetic/design_docs/eidetic_docs/implementation_strategy/2026-11-01_memory_gates_plan.md`.
Current-source follow-ups for restored reader recovery and clipped research text
are tracked in [the recovery plan](2026-11-01_retained_reader_recovery_plan.md).
Later source tests do not extend the original native qualification.

Capture core (2026-11-06): sealed and unsealed source capture, verification, recall minting and sealed structured results run in Eidetic (`eidetic::capture`, `eidetic_search::recall_mint`); Turnstone keeps the Fleece annotator and the receipt, saved-source and recovery files. Detail in [the page capture plan](2026-08-28_page_capture_plan.md).

Rust policy (2026-12-31): the working toolchain follows stable. Qualify the shared Rust 1.101 minimum separately. Canonical policy: `mere/design_docs/2026-08-12_family_composition_thesis_brief.md`, section "Shared Rust toolchain and minimum version".

Murm source adoption (2026-10-13) is tracked in
`murm/design_docs/archive_docs/2026-11-02/2026-10-13_murm_family_move_plan.md`. Active consumer roots
use the imported transport supplier and coherent Mere/Dramatis/p2panda
composition patches. Compile and software-test receipts are scoped to this
cutover; previous physical and headed receipts retain their original inputs.

This is the canonical index for active Turnstone documentation. A document's
own dated status still matters, but this index decides what is in the active
set.

## Working principles for AI assistants

- Terminology (2026-09-20): use **participant** for platform admission and
  **servitor** for resident helpers. **Denizen** belongs to Isometry's simulation
  vocabulary, per `mere/design_docs/TERMINOLOGY.md`. Existing `Denizen*` APIs,
  saved paths, signed scopes, facet names, action IDs, and event IDs keep their
  compatibility spellings.

- Read this index and [the documentation policy](DOC_POLICY.md) before changing
  code or plans.
- Verify the live tree, current branch, dependencies, and dirty paths before
  treating status prose as authority. Current code and an explicit active plan
  outrank stale summaries; reconcile the prose in the same pass.
- Preserve unrelated work. Inspect staged paths immediately before committing,
  and commit only the paths owned by the current slice.
- Work directly on `main` when there is one worker and no collision. Avoid
  branches, pull requests, and worktrees unless isolation is needed; merge and
  prune temporary lanes when it is no longer needed.
- Keep authority boundaries sharp: Turnstone owns product actions and policy,
  Mere owns reusable graph/projection primitives, and Genet engines own
  document behavior. Promote a shared contract when a real consumer forces it.
- Name the actual document format in user-facing choices (Djot, Markdown,
  Gemtext, and so on); use document when no format has been selected. Preserve
  provider, route, schema, action and compatibility-format identities.
- Use one action catalog and one observable state spine. UI, automation, and
  accessibility should consume the same named actions and facts.
- Apply graph camera edits through the owning pane's `with_graph_pane` boundary.
  Each render/input pass installs its cached viewport; a runtime-only camera
  change is lost at the next pass. Native badge edits that bypass Actions share
  the primary/lens pointer-release persistence boundary.
- Resource journal captures resolve through explicit current showing-surface
  identity before behavior ancestry scopes; resource UUIDs are not surface
  scopes, and current URLs cannot recover historical resource endpoints.
- Match proof to the claim: focused unit tests for state and identity, real
  consumer tests for wiring, restart receipts for persistence, and headed
  interaction receipts for visible UI.
- For Turnstone native verification, launch the application only with an
  explicit isolated `TURNSTONE_ROOT`; flags such as `--list` may reach the app
  entrypoint instead of selecting an inspection mode. Choose a test executable
  from Cargo's `compiler-artifact` metadata for the exact target/profile, never
  from a filesystem glob or by probing executables with `--list`.
- When restoring source snapshots, ensure the compiler sees the restored bytes
  as newer than prior outputs (or otherwise force a fresh compile) before
  claiming a repaired binary; byte-identical file copies can preserve stale
  timestamps and let Cargo reuse the prior artifact.
- Treat a modern canonical facet file as complete authority, including absent
  fields. Snapshot reconstruction defaults belong to legacy migration and must
  not silently change an owner's saved revision token.
- Auxiliary native owner windows request their own redraw after asynchronous
  state updates; the primary/lens redraw fanout does not cover them.
- Private source protection includes raw, decoded and recovery copies plus
  transient derived caches. LocalOnly is a distribution classification, not an
  encryption receipt; custody continuity needs the live binding generation.
  Legacy data retains its identity until an explicitly qualified migration.
- Record sidequests, contradictions, unusual synergies, and still-open gates in
  the active plan. Do not let a successful focused check stand in for a green
  workspace gate.

## Policy

- [Documentation Policy](DOC_POLICY.md): canonical workspace documentation
  rules plus the Turnstone addendum.
- `PROJECT_DESCRIPTION.md`: reserved for the maintainer and not present yet.
  Until it exists, the repository [README](../README.md) stands alone, as the
  local policy addendum specifies.

## Current implementation plans and product direction

- [History page](2026-12-30_history_page_plan.md): address bar, last trail, unfinished pages and recurring pages on Ctrl+T (synthesis D133).
- [Back and Forward menus](2026-12-30_back_menu_plan.md): tab pages and layout crossings on the compass (synthesis D128–D129).
- [Commands, personal panes and workflows](2026-12-31_command_workspaces_plan.md): command coverage, pane placement, targets and workflow authoring across hosts.
- [Personal controls and block panes](2026-12-30_personal_controls_plan.md): Turnstone adoption of command surfaces C6c and C6d.
- [Authoring commands](2026-12-30_authoring_commands_plan.md): bind an exact source and note to a clip command and report owner completion.
- [Arrangement history](2026-12-30_arrangement_history_plan.md): one compass step for a named Open, with each tab’s own history intact (synthesis D127).
- [Reading tab size](2026-12-29_reading_tabs_plan.md): compact document handles in Read (synthesis D126).

- [Opening a named arrangement](2026-12-29_arrangement_activity_plan.md): per-arrangement base activity and source selection (synthesis D125).

- [Activity rail and placement](2026-12-29_activity_rail_plan.md): base stack identity, activity switching and deliberate split, window and drop destinations (synthesis D124).

- [HTML link actions, graph history, and record forms](2026-12-02_browser_graph_actions_plan.md) covers Genet page links, historical graph selection, native Inspect submissions, and their combined desktop verification.
- [Inspect linked data in kept sources](2026-12-02_kept_source_interpretation_plan.md) covers capture-scoped RDFS, DID and WebID inspection, signed JSON-LD blocks and offline reopening. The standards extension covers mixed markup, saved queries and kept validation settings.

- [Turnstone and Graphshell synthesis](2026-12-01_graphshell_synthesis_plan.md): the authored reference browser, one Graphshell runner, stock project and personal overrides, with the [Memory lifecycle](2026-12-01_graphshell_synthesis_plan.md#memory-and-the-eidetic-lifecycle-d55), shared query results, native, web and Companion delivery, migration, performance, code quality and reference app retirement.
- [Browsing sessions in the `browsing` domain](2026-12-23_browsing_domain_plan.md): in progress. Sessions that follow a person to every paired device through Djinn: what moves, what stays on one device, combining two devices and the validator.
- [Large graphs in the desktop app](2026-12-23_large_graphs_plan.md): in progress. The Roster, address bar, toolbar, snapshot and saving when a graph holds 10,000 to 100,000 pages. The map's half is Graphshell's large maps plan.
- [Simulation layers](2026-12-20_simulation_layers_design.md): configurable physical layers of browsing data, rule ownership in the Mere and agreed local motion (D61, D65–D68).
- [How two pages connect, and seeing a change before applying it](2026-12-22_connections_and_preview_plan.md): routes between two pages in sentences, highlighted on the Map, and a preview before a shared change is written. Agreed, not started.
- [Camera commands on the command pane](2026-12-01_pane_camera_commands_plan.md): P1 landed 2026-12-01. `Toggle isometric view`, orbit and tilt change the command pane's saved viewport, so the next pane pass keeps them. Open: `ToggleHeightByDegree` still writes through the pool's compatibility `Deref`.
- [Compare: selection sources, selection commands and shared scenes](2026-10-21_compare_selection_and_shared_scenes_plan.md):
  proposed next slice. A snapshot, live or frozen selection source in `curation`;
  Compare, Show connections, Read in sequence and Search within selection; the
  Graphshell scene format lifted to `pandect` and extended for comparisons.
  Phases 0–2 can start; phase 4 waits on four open questions.


- Resident answer card: source-owner publication, exact-version citations and
  headed I5 acceptance are tracked in
  `mere/design_docs/mere_docs/implementation_strategy/2026-10-28_resident_inference_plan.md`.
  Native I5 is qualified with the pinned GPU model and an offline-origin
  restart. The October 20 embedding continuation is qualified on macOS:
  current SDK intake, real MiniLM fused recall through headed retained sources,
  and an independent cold product/resident pair with a new ask. Its
  receipt (`Code/testing/turnstone/receipts/embedding_recall_20261020/qualification.json`)
  preserves the exact envelope/index, source/citation and private-journal evidence. Turnstone's client integration is recorded in the
  [architecture plan](archive_docs/2026-11-02/2026-07-10_turnstone_architecture_plan.md).

- [Trail recall evaluation](2026-09-02_trail_recall_evaluation_plan.md): private captured-corpus protocol for selecting or rejecting configurable phrase recall against BM25 with held-out ranking and resource budgets.
- [Page capture and provenance](2026-08-28_page_capture_plan.md): ruled path
  for durable node-attached page captures; P1 owner contracts and exact pins
  and its clean-source compile gate are landed. Source-document capture and
  authorized collection search have app consumers; hosted Weld capture,
  offline replay, and the remaining custody work are still open.
- Shared-contract Servo receiving (2026-10-23): the browser surfaces plan
  records the concrete Metal/Cue binding and same-host Genet/Servo receiver;
  Linux/Vulkan and physical platform qualification remain separate.
- Native Orrery selection folds (2026-10-16): qualified on current published
  suppliers with 958 workspace tests, native build, 379 presented create/reopen
  frames and nine reviewed readbacks. The receipt (`Code/testing/turnstone/receipts/graph_folds_20261016/README.md`)
  and pane registry plan section "Native graph folds" retain scope and inputs.
- [Turnstone engine adoption](2026-08-03_turnstone_engine_adoption_plan.md): selectable engine routing, pack activation and [Pelt build prototypes](2026-08-03_turnstone_engine_adoption_plan.md#pelt-build-prototypes), starting with Gemini (Q6).
- [Reticulum browsing](2026-08-03_reticulum_browsing_plan.md): native NomadNet page routing and Micron preview implemented; current shared presentation, typed interaction and independent carrier acceptance scopes.
- [Peer-web reframe](2026-07-28_turnstone_peer_web_reframe.md): current product direction for local-first personal and shared places.

- [Turnstone architecture: open work](2026-11-02_architecture_plan.md): draft, cut from the architecture plan. Alembic workshop residuals, interactive performance, standing follow-ons with triggers, and the open points of the archived rung 5, place port, q-pc, genet_probe and meerkat harvest documents.
- [Unusual-protocols browser: open work](2026-11-02_unusual_protocols_browser_plan.md): draft. Stages S1 to S11, SC5 to SC7, the three-lane tail, accessibility on three systems, and the Errand, native receiving and Hest residuals (Hest H1 to H3 qualified 2026-10-20).
- [User-agent taxonomy: open work](2026-11-02_user_agent_taxonomy_plan.md): draft. U2 view source, U4 bookmark taxonomy, B3 Servo/Graft, B4 browser operations, Windows hosted consumer checks (D8 to D17), and origin, profile, device and app scopes (O10 to O23; product forks O8 and F1 to F8 ruled in D5 to D7 and D18 to D25, reconciled against Genet, Inker, Graphshell and Dramatis). D26 covers the compass’s page and Trail cues. D28 covers live Genet child tiles and the three site settings. D29 reopens browser extensions, with test results for Weld and Scry in O25.
- [Release hardening](2026-12-10_release_hardening_plan.md): plan. Certificate, transport and local badware-list security (R1, D1), package/signed-manifest updater and optional Servo/Weld engine-pack security cadences over a Genet+Scry base release (R2, D2, D3). Gates browsing the open web.
- [Retained clip receiver: open work](2026-11-02_retained_clip_receiver_plan.md): draft. Personal vault migration, editor input, audio, formats, P6 policy and the quality limits.
- [Pane registry, graph views and shell composition: open work](2026-11-02_pane_registry_and_graph_panes_plan.md): Turnstone adoption and acceptance under synthesis D44. A2 (partly built), A3, A4/A5 acceptance, A7, A8, deferred decisions and the reader CPU/FPS item.
- [Page lifecycle: open work](2026-11-02_page_lifecycle_plan.md): draft. The named-recipient gate, L-P2 to L-P6, platforms and durability.
- [Browser surfaces implementation: open work](2026-11-02_browser_surface_implementation_plan.md): draft. A0, S0 (shallows), X0, the E0 tails, default Servo correctness, accessibility and Cue platform qualification.
- [Integrate the Graphshell app into Turnstone](2026-10-28_graphshell_host_plan.md): native integration, Companion and embedded viewer gates supporting the synthesis plan. N1 opened and restored a resident graph in the headed Windows run. N2 moves the remaining workflows and retires the standalone app. D3 records how producers attach to the frame and how support is verified.
- [Graphshell tree migration inventory](2026-09-27_graphshell_tree_migration_inventory.md): the app's migration onto one Cambium tree; moved from Mere with the app (D113).
- [Co-op harness](2026-11-11_coop_harness_plan.md): in progress; the first headed single-desktop baseline verified 2026-11-12 (Fedora). `support/graphshell-coop` repaired as `mere:engine-split D129` and `D130` rule: fixture custodian, a grant from Graphshell's own code, Turnstone-rooted two-repository builds, a single-desktop baseline with a positive control; the two-machine phases unverified since 2026-10-24.

## Current architecture, audits, and design records

- [Dead and redundant code audit](2026-12-20_dead_code_audit_brief.md): unused and duplicated code in Turnstone, Mere, Cambium and Graphshell at `main` on 2026-12-20, with a recommended action for each finding; historical baseline before synthesis D59–D69.
- [Dead code verdicts](2026-12-20_dead_code_verdicts_brief.md): what each audited piece is worth against the live code and the plans, with a verdict of adopt, keep, replace, delete or fix; the four choices are answered in synthesis D59–D62, with follow-ups in D63–D69; what was carried out on 2026-12-22 and what remains.
- [Viewer build audit](2026-11-07_viewer_build_audit_brief.md): what the app's web viewer is for, what it pulls, and its build rulings of 2026-11-07 and 11-08; moved from Mere with the app (D113).
- [Redshank episode surface](2026-09-14_redshank_episode_surface_plan.md):
  Includes [Hocket and Redshank on one output](archive_docs/2026-12-27/2026-12-27_hocket_audio_plan.md).
  Turnstone as the listening port's second host — the contributed compact dock
  as an episode tile, enclosure routing, one app-owned audio and model
  authority, and the item/progress/note graph projection. Landed; the fetch
  path closed 2026-09-22 through Mere's fetch handle and the pins are
  aligned. Embedded selected text-note retention has an October 20 headed
  source-absent cold/export receipt using a typed owner-model fixture; full
  owner authoring/menu, embedded audio and microphone gates remain separate.
- [Turnstone surfaces in Cambium](2026-07-15_turnstone_surfaces_in_cambium.md): mapping from product surfaces to Cambium components or non-Cambium lanes.
- [Turnstone founding](2026-07-08_turnstone_founding.md): naming, role swap, and original sequencing, with later authority corrections called out in the document.
- [Gloss composite pane](2026-07-20_gloss_composite_pane.md): configurable navigation and operational overview; September 29 implementation adds Downloads by default, moves object handling into Inspector, and preserves saved arrangements while retiring Steward/Apparatus panes. Automated and native restart gates pass; shared diagnostics live in `mere-apparatus`.
- [Recycle bin and Athanor](2026-07-20_recycle_bin_athanor.md): recoverable deletion, identity-preserving restore, and eventual permanent forgetting.

## Completed plans and receipts

- [Turnstone's ladder](2026-11-12_ladder_plan.md): superseded 2026-11-14. Records the prior build proposal and the removal of the L1 prototype.
- [Retained semantic projection](2026-10-30_retained_projection_plan.md):
  shared Genet geometry traversal, Cambium and Turnstone receiving, bounded
  accessibility admission comparisons, layout-only frame preparation, and
  completed local native performance qualification. Its Findings record the remaining Arrange publication hot spots (the publication cue); the performance follow-up is in the architecture plan's open work.

## Archived 2026-11-02

Landed, superseded, cut or historical documents were moved whole to `archive_docs/2026-11-02/`
(Mark, 2026-11-02: "Everything, drafts first"; "Archive all 8"). Each carries a dated
header naming its landing commit and where its open points went; open points live in the
2026-11-02 successor plans. Run evidence is in `archive_docs/receipts/` (see below).

- [Turnstone place port](archive_docs/2026-11-02/2026-07-28_turnstone_place_port_plan.md): shared-place composition and the two-peer acceptance path; landed, macOS baseline qualified 2026-10-19.
- [Turnstone rung 5 panes](archive_docs/2026-11-02/2026-07-14_turnstone_rung5_panes_plan.md): pane, surface-composition, focus, workbench and window foundations; slices A to F landed.
- [Browser/resource handoff, 2026-10-08](archive_docs/2026-11-02/2026-10-08_browser_resource_handoff.md): the resource-integration resume point; its done-conditions were applied 2026-10-09.
- [q-pc lane handoff, 2026-10-14](archive_docs/2026-11-02/2026-10-14_qpc_lane_handoff.md): stale lane snapshot.
- [Relationship navigation and visible pane bindings](archive_docs/2026-11-02/2026-10-21_relationship_navigation_and_pane_bindings.md): landed 2026-10-21.
- [Genet probe automatability](archive_docs/2026-11-02/2026-07-17_genet_probe_automatability_plan.md): slices 1 to 5 landed; the crate is genet's taproot.
- [Reader appearance isolation](archive_docs/2026-11-02/2026-09-05_reader_appearance_isolation_plan.md): landed 2026-09-06 (native verification is in its receipts file).
- [Platform families audit](archive_docs/2026-11-02/2026-08-03_platform_families_audit.md): superseded; its one recommendation was executed.
- [Browser gap analysis](archive_docs/2026-11-02/2026-08-17_smolweb_browser_gap_analysis.md): historical gap map and acceptance ledger.
- [Livery and Buckram dependency cutover](archive_docs/2026-11-02/2026-08-21_livery_buckram_dependency_cutover.md): done 2026-08-21.
- [Command palette open lag](archive_docs/2026-11-02/2026-08-22_command_palette_open_lag.md): closed with measured receipts.
- [Turnstone architecture plan](archive_docs/2026-11-02/2026-07-10_turnstone_architecture_plan.md): rungs 1 to 7, the meerkat funeral, toolkit migration, Alembic receiving, source and service boundaries and native frames; cut (history only).
- [Unusual-protocols browser plan](archive_docs/2026-11-02/2026-10-06_unusual_protocols_browser_plan.md): rulings U1 to U17, AC1 to AC6, SC1 to SC4, Errand adoption, native receiving and Hest H1 to H3 history; cut (history only).
- [User-agent taxonomy plan](archive_docs/2026-11-02/2026-08-03_user_agent_taxonomy_plan.md): U0 to U5 and B0 to B4 history; cut (history only).
- [Retained clip receiver plan](archive_docs/2026-11-02/2026-10-11_retained_clip_receiver_plan.md): receiver stages S1 to S11; cut (history only).
- [Pane registry plan](archive_docs/2026-11-02/2026-08-08_pane_registry_and_graph_panes_plan.md): lanes A0 to A8, folds and scenes; cut (history only).
- [Page lifecycle plan](archive_docs/2026-11-02/2026-09-06_page_lifecycle_plan.md): rulings L1 to L7 and the research workflow R0 to R4; cut (history only).
- [Browser surfaces implementation plan](archive_docs/2026-11-02/2026-08-25_browser_surface_implementation_plan.md): T0 to E0.2 and the Cue receiving history; cut (history only).
- [Sky home daily timeline](archive_docs/2026-08-26/2026-08-26_sky_home_timeline_plan.md): landed T5a astronomy consumer with an exact-source retained pane and headed receipt (`Code/testing/turnstone/receipts/sky_home_20260826/README.md`).

Recovered research, not current direction (archived whole, unchanged, by Mark's ruling; their relative links into the
deleted Graphshell docs tree are dead by design):
[RSS/Atom feed graph model](archive_docs/2026-11-02/2026-03-28_rss_feed_graph_model.md),
[Smolnet dependency health audit](archive_docs/2026-11-02/2026-03-28_smolnet_dependency_health_audit.md),
[Smolnet follow-on audit](archive_docs/2026-11-02/2026-03-28_smolnet_follow_on_audit.md),
[Smolweb browser capability gaps](archive_docs/2026-11-02/2026-04-09_smolweb_browser_capability_gaps.md),
[Smolweb discovery and aggregation signals](archive_docs/2026-11-02/2026-04-09_smolweb_discovery_and_aggregation_signal_model.md),
[Smolweb graph enrichment and accessibility](archive_docs/2026-11-02/2026-04-09_smolweb_graph_enrichment_and_accessibility_note.md),
[Smolnet capability model and scroll alignment](archive_docs/2026-11-02/2026-04-16_smolnet_capability_model_and_scroll_alignment.md),
[Smolweb compliance and Middlenet HTML contract](archive_docs/2026-11-02/2026-04-16_smolweb_compliance_and_middlenet_html_contract.md).

## Archived receipts

Per core section 8, each archived plan keeps one file in `archive_docs/receipts/` with its evidence index and old-to-main hash
table. The run evidence itself is in `Code/testing/turnstone/receipts/`, `.../design_docs_receipts/` and `.../support_receipts/`
(moved out of the repository 2026-11-02; Mark: "Move all, fixture to tests/"). Files for plans archived on 2026-10-30 and 2026-11-01:
[retained projection](archive_docs/receipts/2026-10-30_retained_projection_plan_receipts.md),
[retained reader recovery](archive_docs/receipts/2026-11-01_retained_reader_recovery_plan_receipts.md).

Receipt-like documents, moved under their own stem (Mark: "Own stem in receipts/"):

- [Screen-reader pass](archive_docs/receipts/2026-08-20_screen_reader_pass_receipts.md): manual Narrator and UIA acceptance record for the Frozen Projection pane.
- [Shared diagnostics and Gloss/Inspector adoption](archive_docs/receipts/2026-09-29_shared_diagnostics_gloss_inspector_receipts.md): September 30 combined source graph, 635 workspace tests, five native Sky/Diagnostics images.
- [Current consumer qualification](archive_docs/receipts/2026-10-13_current_consumer_qualification_receipts.md): the October 13 to 14 consumer qualification narrative (was not indexed before).
- [Pane inventory](archive_docs/receipts/2026-08-09_pane_inventory_receipts.md): A0 inventory of pane kinds, sources, multiplicity and registry targets.
- [Meerkat harvest](archive_docs/receipts/2026-07-18_meerkat_harvest_receipts.md): port, note or leave audit made before retiring the donor application; the "Noted" backlog is carried by the architecture successor.

Receipts files for archived plans:
[turnstone_architecture](archive_docs/receipts/2026-07-10_turnstone_architecture_plan_receipts.md), [unusual_protocols_browser](archive_docs/receipts/2026-10-06_unusual_protocols_browser_plan_receipts.md), [user_agent_taxonomy](archive_docs/receipts/2026-08-03_user_agent_taxonomy_plan_receipts.md), [retained_clip_receiver](archive_docs/receipts/2026-10-11_retained_clip_receiver_plan_receipts.md), [pane_registry_and_graph_panes](archive_docs/receipts/2026-08-08_pane_registry_and_graph_panes_plan_receipts.md), [page_lifecycle](archive_docs/receipts/2026-09-06_page_lifecycle_plan_receipts.md), [browser_surface_implementation](archive_docs/receipts/2026-08-25_browser_surface_implementation_plan_receipts.md),
[place port](archive_docs/receipts/2026-07-28_turnstone_place_port_plan_receipts.md),
[rung 5 panes](archive_docs/receipts/2026-07-14_turnstone_rung5_panes_plan_receipts.md),
[genet probe](archive_docs/receipts/2026-07-17_genet_probe_automatability_plan_receipts.md),
[reader appearance isolation](archive_docs/receipts/2026-09-05_reader_appearance_isolation_plan_receipts.md) (includes the folded native verification receipt),
[browser/resource handoff](archive_docs/receipts/2026-10-08_browser_resource_handoff_receipts.md),
[q-pc lane handoff](archive_docs/receipts/2026-10-14_qpc_lane_handoff_receipts.md),
[browser gap analysis](archive_docs/receipts/2026-08-17_smolweb_browser_gap_analysis_receipts.md),
[Livery and Buckram cutover](archive_docs/receipts/2026-08-21_livery_buckram_dependency_cutover_receipts.md),
[command palette open lag](archive_docs/receipts/2026-08-22_command_palette_open_lag_receipts.md).

Foundation source adoption (2026-10-19): canonical promoted-family revisions and consumer source validation are recorded in `mere/design_docs/mere_docs/implementation_strategy/2026-10-28_family_promotion_plan.md`. Existing application and domain authority remain with their owning components.

The [page lifecycle plan](2026-11-02_page_lifecycle_plan.md#public-site-discovery-controls-2026-11-04)
records Turnstone's public site advertisements, subject/abstract browsing,
worker-validated opening and their local-peer qualification. Gemot owns the
shared catalogue/workflow rules; Murm carries their bounded opaque hints.

The page lifecycle plan records the November 5 native catalogue trials and their synthetic identity/offline boundaries.

The page lifecycle plan also records explicit member-only catalogue publication, encrypted hints/journals/bodies, custody UI cleanup and the separate headed protected-metadata trial. Shared encryption and audience contracts live in Gemot S6.
