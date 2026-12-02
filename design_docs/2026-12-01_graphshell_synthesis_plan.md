# Turnstone and Graphshell synthesis and UI consolidation

**Date:** 2026-12-01
**Status (2026-12-01):** In progress. P1 landed. P0 and P2–P6 are open: each has a first slice in the tree and unmet done-conditions (see Progress, audit entry).

**Scope:** Reconciling the two parallel Cambium graph-browser implementations in this repository—native Turnstone (`../src/`) and the relocated Mere reference host (`../ports/graphshell/src/` and `../ports/graphshell/src/web_tree.rs`)—into one domain layer, one shell and pane architecture, and one calm visual grammar, while preserving the read-only WebGL2 site viewer (`T7`) and `Turnstone Companion` browser extension (`H5r`) tracked in [the Graphshell host plan](2026-10-28_graphshell_host_plan.md).

Receipts from this plan's runs go to `archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md`, never into this plan ([DOC_POLICY](DOC_POLICY.md) §8).

## Decisions

### graphshell_synthesis D1: resident records publish through `ContextIndex` (2026-12-01)

Mark, 2026-12-01, asked whether P3's side-channel (`ExternalRecordMirror`, keyed by `"invited"` or `resident:<domain>`) should stay: "Extend ContextIndex". A resident or invited pane's focused record is published per pane like every other pane's context, and the mirror is deleted. How a provider's session hands the record to the app is open (Open questions).

Links: area panes · plans P3 · summary external records publish through ContextIndex, not a second channel

### graphshell_synthesis D2: Graphlets shows real subgraphs (2026-12-01)

Mark, 2026-12-01, asked what Roster's Graphlets tab shows: "Real subgraphs". The connected-components rows are removed; the tab reads `incipit::roster::build_subgraph_rows` once Turnstone has a subgraph source, and is empty until then.

Links: area roster · plans P4 · summary Graphlets lists subgraphs, never computed components

### graphshell_synthesis D3: the Utility Drawer holds the plan's tools only (2026-12-01)

Mark, 2026-12-01, asked whether the nine kinds P2 placed in the drawer stay: "Plan's five only". `Inspect`, `Arrange`, `Trail` and `Resource neighborhood` open in the drawer, with `Relationships` when it is a pane kind; `Settings`, `Gloss`, `Transcript`, `Device receipts` and `Frozen projection` open beside the focused pane. Placement is a property of the pane's registry entry.

Links: area panes · plans P2 · summary drawer membership is Inspect, Arrange, Trail, Relationships, Resource neighborhood

### graphshell_synthesis D4: sessions publish records through Cambium's surface contract (2026-12-01)

Mark, 2026-12-01, asked where a provider's session hands its record to the app, a Turnstone-side outbox or Cambium's contract: "Cambium contract method". `cambium::RetainedSurfaceSession` gains an additive provided method and Cambium a host-neutral record type, so every host's sessions can publish context; Turnstone's shell reads it into `ContextIndex` per pane (D1).

Links: area panes · amends graphshell_synthesis D1 · plans P3 · summary a session's published record is part of Cambium's surface contract

### graphshell_synthesis D5: the tab is Subgraphs; folds first, then forme-tree subgraphs (2026-12-01)

Mark, 2026-12-01, asked which source feeds the tab, folds by membership relation or incipit's `SubgraphRef`: "I do wonder if graphlets weren't obviated… but i'm down with both, 3". They were: Mere's `TERMINOLOGY.md` retired *graphlet* for *subgraph* on 2026-09-05, so the tab is named `Subgraphs`. It lists folds (the grouping in `ports/graphshell/src/web_tree/grouping.rs`, lifted to `graphshell/host`) as its first section, and `SubgraphRef` rows through `build_subgraph_rows` as a second once Turnstone holds a `GraphTree`.

Links: area roster · amends graphshell_synthesis D2 · applies mere TERMINOLOGY graphlet retirement · plans P4 · summary Subgraphs lists folds, then forme-tree subgraphs

### graphshell_synthesis D6: lifts go into the existing host crates (2026-12-01)

Mark, 2026-12-01, asked to ratify where P0's lifts landed and place the remaining five: "Ratify, same for the rest". Pure graph operations go in `incipit` or `graphshell-host`, Cambium views beside `cambium`; there is no `graphshell-ops` crate.

Links: area stack · plans P0 · summary lifted modules fold into existing host crates

## Structural diagnosis

`ports/graphshell/src/` carries roughly 120 modules beside Turnstone's `src/`, linked today by four narrow imports (`sheet_theme`, `product::EDITABLE_RELATIONS`, `goal_surface`, and `link_inspection`, plus `graphshell_dramatis_pane`). Three structural splits produced the overlap:

1. **Authority-wrapper coupling (`MereHost<B>` vs. `GraphRuntimePool`).** Reusable graph operations in `../ports/graphshell/src/product.rs`, `query_views.rs`, and `projection_compile.rs` take `&mut GraphshellApp<B>` or `&mut MereHost<B>`, although most of their work operates purely on `&Graph` or `&mut Graph` (`incipit-graph`). Because Turnstone mutates graphs through `App`, `GraphRuntimePool`, and its `Action` spine, Turnstone grew parallel subsets (`../src/scene_state.rs`, `relationship_navigation.rs`, `arrange_pane.rs`, `cambium_pane.rs`).
2. **Opposite Cambium layout models.** `../ports/graphshell/src/web_tree.rs` mounts a single flex tree with a bounded `300px` right `Graph tools` drawer (`TOOLS_DOCK_MIN_WIDTH = 900`, collapsing to an overlay below `900px` so the canvas keeps at least `600px`) and ~12 vertical disclosures. Turnstone mounts a multi-surface `workbench::Workspace` where auxiliary tools default to `PlacementPolicy::BesideFocused` (halving stage width repeatedly without a minimum-width guard), while `ChromeSurfaces` floats absolute menus, omnibar modes, and cards above a crowded `36px` bar.
3. **Sealed resident sub-app (`publishes: NONE`).** In [src/panes/registry.rs](../src/panes/registry.rs), `turnstone.resident-graph` and `turnstone.invited-graph` mount `MereView` with `publishes: NONE`, keeping `MereView`'s own inner toolbar, layout buttons, `Kept pages`, `Co-op` slab, and `104px` detail strip instead of driving Turnstone's `Inspect`, `Arrange`, and `Trail` panes through `ContextIndex`.

**Synthesis rule:** Never keep two implementations of the same capability across `src/` and `ports/graphshell/src/`. Pure `&Graph` / `GraphDelta` operations and host-neutral Cambium views move into `graphshell/host/` alongside `cambium`, `cartography`, `incipit`, `mere-view`, and `mere-overmap`; product shell composition lives once in `turnstone`; and `ports/graphshell/web` narrows to a thin Wasm viewer and browser-extension mount over those shared crates.

## Deduplication matrix

| Aspect | Surviving base | Harvested from the counterpart | Retired after parity |
| --- | --- | --- | --- |
| Workspace layout and tool stations | Turnstone `workbench::Workspace` (`OuterWorkspace`) in [src/pane.rs](../src/pane.rs) for center Stage splits, multi-window lenses, and live apertures. | Bounded right Utility Drawer (`320px` docked at `>= 900px`, overlay below `900px`) and `.forme-drop-cue` split/stack drop previews from [ports/graphshell/src/web_tree.rs](../ports/graphshell/src/web_tree.rs). | Defaulting auxiliary panes (`Inspect`, `Trail`, `Gloss`, `Arrange`) to 50/50 stage splits; `src/panes/legacy_bridge.rs` and `blueprint.rs` shims once migrated. |
| Top chrome, scope nav, and command dispatch | Turnstone `ChromeSurfaces`, `cambium::scope_navigation`, `CommandCatalog` (`>` lane), and `ActivityRail` ([src/chrome_view/append_window_navigation.rs](../src/chrome_view/append_window_navigation.rs)). | Responsive popup/input clamping from `web_tree`; moving chrome-placement toggles out of primary menus into `Settings`. | `web_tree/{controls, navigation, location, scope_navigation}.rs`; non-navigation modal variants of `OmnibarMode`. |
| Prompts, trust gates, and protocol forms | Surface-Anchored Sheets generalizing `DecisionCard` in [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs) per tile or pane. | Inline validation and stale-revision refusal clarity from `ports/graphshell` action forms and `chirograph` JSON-Schema forms. | `OmnibarMode::{SmolwebInput, SmolwebSubmission, MicronForm, SmolwebSubmissionResult, GeminiIdentity, GeminiTrust, Place, RenameSession}` hijacking the address bar. |
| Focus cards and selection previews | `cambium::focus_card_with_body` + [src/focus_card.rs](../src/focus_card.rs) + Scenograph context recipes. | Occurrence-scoped selection durability and multi-card paging cues from `web_tree/focus_card.rs`. | `ports/graphshell/src/web_tree/focus_card.rs`. |
| Reading surfaces and document tiling | Turnstone `workbench_pane` + `reading_view` + `pelt-core` multi-engine (`genet.livery`, `genet.reader`, `scry`, `weld`, `servo`, `smolweb`). | Visual drag-to-tile split/stack drop targets from `web_tree/forme.rs`; persistent Tile Identity Bar (`[emblem] Title · host`) even when single-tabbed. | `ports/graphshell/src/web_tree/{forme, reading}.rs` for product editing once `T4` viewer routes mount shared Cambium components. |
| Graph manifest (`Roster`) | Turnstone `RosterPane` (`cambium::data_grid` + `ProjectionTable` in [src/cambium_pane.rs](../src/cambium_pane.rs)) with viewport-proportional column widths. | `graphshell/host/crates/incipit/src/roster.rs` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`) plus `field_inspection.rs`, `web_tree/grouping.rs`, `query_views.rs`, and `promoted_links.rs`. | Stub `"has no gatherer yet"` tabs in `cambium_pane.rs`; fixed `240 + 360` px grid columns on live viewports; duplicate `web_tree/field_inspection.rs` and `web_tree/query_view.rs` wrappers. |
| Arrangement, physics, and scene studio (`Arrange`) | Turnstone `ArrangePane` (`cambium::setting_row` over typed specs in [src/arrange_pane.rs](../src/arrange_pane.rs)). | `web_tree/backdrop.rs`, `dynamics_inspection.rs`, `projection_compile.rs`, `projection_compare.rs`, and `projection/{crystal, partition_zoom, contexts, scene_marks}.rs`. | Separate `web_tree/physics.rs` and `speed_bar.rs` trees once shared Cambium physics sections cover both hosts. |
| Resident and co-op graphs (`Chirograph` / `Djinn`) | Native Turnstone `Map` + `Inspect` + `Arrange` + `Trail` over a `Chirograph` / `MereRouteSession` adapter publishing `GRAPH \| MEMBER` to `ContextIndex`. | `PortableCardV1` detail rows, `chirograph` JSON-Schema `Record actions` forms, and `coop::OwnerPanel` / `Invited graph` handshake from [src/resident_graph.rs](../src/resident_graph.rs). | Mounting `MereView`'s inner toolbar, layout buttons, and `104px` detail slab inside Turnstone (`mere-view` stays a CLI/host test fixture in `graphshell/host`). |
| Capture, history, and goal traversal (`Keep` + `Trail`) | Eidetic `capture` (sealed bytes/claims) + `incipit_session::access::AccessRecord` and `graphshell_rdf_trail` (`H-A`). | `goal_surface` and `link_inspection` lifted across local and resident graphs; `ports/graphshell/src/capture.rs` retained solely as the Companion extension batch-intake adapter writing `AccessRecord`s. | `BrowsingTrace/v1` as a live parallel history store (keep import-only migration); resident-only lock-in of `goal_surface`. |
| Theme and stylesheet pipeline (`Tabard`) | Turnstone `ApplicationSettingsProvider` + `LiveSettingsHandle` + `themed_sheet` ([src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs)). | `ports/graphshell/src/appearance.rs` CSS-role fallback and custom-mode resolution rules merged into `tabard` / `cambium` where missing. | Static `cambium_shell_sheet()` on live `Roster`/`Inspector`/`Arrange` panes; hardcoded dark RGBs in `ui.rs`; `ports/graphshell/src/appearance.rs`. |
| Djot guest blocks and Alembic workshop | `block_pane.rs` + `block_editing.rs` (`PaneHost` trait lifted to `graphshell/host`) for Djot blocks; [src/alembic_workshop.rs](../src/alembic_workshop.rs) for Alembic. | `woodshed_passage` block integration, `vector-sheet` `SheetLeaf` painting in Turnstone's Djot/Knot lane, and any missing sealed-epoch lease test from `GraphshellWorkshop`. | Standalone `graphshell-alembic` binary and `ports/graphshell/src/alembic_workshop.rs`. |

## Module disposition for `ports/graphshell`

1. **Promote to `graphshell/host/` (pure `&Graph` / `&mut Graph` ops and shared Cambium views):**
   - `product.rs` (pure `&Graph` / `GraphDelta` product ops, relation labels, and facet/codicil helpers split from `MereHost` callers)
   - `field_inspection.rs`, `access_inspection.rs`, `link_inspection.rs`, `promoted_links.rs`, `responsive_links.rs`
   - `query_views.rs` (pure `&mut Graph` half alongside `mere-view/query`)
   - `sheet_theme.rs`, `block_editing.rs`, `block_pane.rs`, and `ports/graphshell/blocks`
   - `projection_compile.rs`, `projection_compare.rs`, `projection_dynamics_compare.rs`, `projection_save.rs`, `node_presentation.rs`, `presentation_binding.rs`
   - `ports/graphshell/dramatis-pane` (`graphshell-dramatis-pane` -> `graphshell/host/crates/cambium/dramatis-pane`)
2. **Absorb into `src/` (native Turnstone panes and workflows):**
   - `goal_surface` UI integration across local and resident `Trail` / `Resource neighborhood`
   - `web_tree/backdrop.rs`, `web_tree/dynamics_inspection.rs`, and `web_tree/product/projection/*` into `ArrangePane`
   - `web_tree/grouping.rs` into `RosterPane` (`Graphlets` / folds)
   - `transfer.rs` and `transfer_endpoint.rs` into Turnstone's Sync & Sharing surface
   - `moot_resources.rs`, `practice_workspace.rs`, `practice_disclosure.rs`, `capsule_applet.rs`, and `distillery_w1.rs` as on-demand `SurfaceProvider` panes publishing `ContextIndex` targets
3. **Keep in `ports/graphshell/web/` (web presenter and browser extension):**
   - `viewer.js` / `mount.js` + `graphshell-physics-worker` (`<= 3.50 MiB` gzip WebGL2 read-only presenter, `T5`/`T7`)
   - `web/extension` (`Turnstone Companion` Firefox/Chromium add-on + `capture.rs` / `browser_storage.rs` intake adapter, `H5r`)
4. **Retire after parity gates:**
   - `ports/graphshell/src/alembic_workshop.rs`, `mere_host_alembic.rs`, and `src/bin/graphshell_alembic.rs`
   - `web_gpu.rs`, `component.html`, and duplicate `web_tree/{focus_card, scope_navigation, controls, location, navigation, reading, forme, appearance}.rs`

## Unified UI specification

1. **Top Chrome Bar (`38px`, three zones):**
   - **Left:** Stone mark (session/window menu), `[< ^/v >]` 2D scope/history cluster, and `Reload/Stop`.
   - **Center:** Centered Address / Scope Pill (`max-width: 560px`, flanked by unobstructed `app-region: drag` strips). Activating it or pressing `Ctrl/Cmd+L` anchors the Omnibar popup directly to the pill (`min(CARD_W, win.w - 16px)`), never showing two overlapping address inputs.
   - **Right:** Active-member quick actions (`Keep/Kept`, `Related` popover, contextual media pill) and native-metric window controls. Workspace tool toggles move to the Activity Rail.
2. **Activity Rail (`44px` left, default on, collapsible):**
   - **Stage views:** `Map`, `Read`, `Roster`, `Overmap`.
   - **Utility Drawer tabs:** `Inspect`, `Arrange`, `Trail`, `Places / Co-op`.
   - **Footer:** `Settings` and `Djinn / Custody` lock state.
3. **Primary Stage (`workbench::Workspace`):**
   - Hosts spatial canvases (`Map`, `Overmap`), live document tiles (`Read`), full-table `Roster`, `Shared document` / `Block` authoring, and `Compare` views.
   - Every `Read` tile displays a persistent Tile Identity Bar (`[emblem] Title · host  [Aa] [Find] [x]`) and a warm-neutral default paper/ink fallback for unstyled `genet.livery` documents.
4. **Utility Drawer (`320px` right station):**
   - Auxiliary tools (`Inspect`, `Arrange`, `Trail`, `Relationships`, `Resource neighborhood`) open as tabs in one Utility Drawer instead of halving Stage width.
   - At `win.w >= 900px` the drawer docks beside the Stage; below `900px` it slides over the Stage as a dismissible overlay so Stage width stays `>= 580px`. Dragging a tab onto the Stage with `.forme-drop-cue` promotes it to a Stage split or Lens window.
5. **Surface-Anchored Sheets:**
   - Protocol inputs (`SmolwebInput`, `MicronForm`), trust/identity ceremonies (`GeminiTrust`, `GeminiIdentity`), permissions, and HTTP auth mount at the top of the requesting tile or pane rather than taking over `OmnibarMode`.
6. **Information and theme hygiene:**
   - **Canonical user-facing names** (preserving existing serialized kind tags and scenario action aliases where tested): `Map`, `Read`, `Overview` (`Gloss`), `Roster`, `Inspect`, `Arrange`, `Trail`, `Overmap`, `Settings`. `PaneContent::Registered` always resolves human display names instead of raw `turnstone.*` identifiers.
   - **Progressive provenance:** human labels, domains, timestamps, and verification/audience badges show first; raw UUIDs, `ni:///sha-256`, `blake3`, `mere://saved-source/sealed-v1/...` URIs, raw JSON, and `: none` Inspector rows collapse behind `Evidence & Digests` / `Show empty fields`.
   - **Density-adaptive canvas labels:** show truncated single-line labels under all visible nodes when `<= 40` nodes are in view, culling by priority/focus only on bounding-box collision.
   - **Complete Tabard token discipline:** zero hardcoded dark RGBs in chrome sheets, live `cambium_sheet(&appearance)` across every Cambium pane, consistent `10px 14px` container padding and `6px` control-row gaps, and distinct `Primary`, `Neutral`, and `Destructive` button treatments.

## Phases and done-conditions

### P0. Lift shared graph and view modules into `graphshell/host`
Extract pure `&Graph` / `&mut Graph` (`GraphDelta`) operations and host-neutral Cambium views out of `ports/graphshell/src/` into `graphshell/host/` (`sheet_theme`, `product` pure ops and relation vocabulary, `field_inspection`, `access_inspection`, `link_inspection`, `promoted_links`, `query_views` pure half, `goal_surface` view, `block_editing` + `block_pane`, and `dramatis-pane`).
- **Done when:** the root `turnstone` package has zero Cargo dependency on `ports/graphshell`, both `turnstone` and `ports/graphshell/web` build and pass tests against `graphshell/host`, and `GraphRuntimePool` and `MereHost` call the same functions. Landed 2026-12-01 (`graphshell` `5080254c`: `sheet-leaf::surface_theme`, `incipit::relations`, `graphshell-host::{access_inspection, field_inspection, link_inspection, goal_surface}`, and `graphshell-dramatis-pane` lifted into `graphshell/host`; `turnstone` root dependency on `ports/graphshell` removed). Remaining `block_editing`/`block_pane` lift tracks with P5 Djot guest-block mounting.

### P1. Stylesheet, vocabulary, and layout papercut consolidation
Route Turnstone Cambium panes (`Roster`, `Inspector`, `Arrange`, `Settings`) through live Tabard tokens, remove hardcoded dark RGBs in chrome sheets, add container padding, button-row gaps, and destructive button styling, fix `PaneContent::Registered` human display-name lookup, add clean `.frisket-tabbar` header separation, clamp `Omnibar` and `DecisionCard` widths to `win.w - 16.0`, fix merged-toolbar `ChromeMenu` height math, and make `Roster` grid columns viewport-responsive.
- **Done when:** unit tests verify human pane labels (`Settings`, `Arrange`) while preserving `turnstone.*` tags, narrow (`720px`) and wide (`1440px`) chrome layouts clamp `Omnibar`, `DecisionCard`, and `ChromeMenu` within the window without clipping, `Roster` scales column widths cleanly across narrow and wide viewports, and live light/dark Tabard tokens cover chrome and Cambium panes with workspace `cargo test`, `cargo clippy`, and `house` checks green. Landed 2026-12-01.

### P2. Stage + Utility Drawer architecture and Omnibar de-modalization
Add the bounded `Utility Drawer` station (`320px` docked at `>= 900px`, overlay below `900px`, tear-outable with `.forme-drop-cue` previews), enable the `ActivityRail` and 3-zone Top Chrome Bar, move chrome-placement toggles into `Settings`, and migrate protocol/trust/rename prompts out of `OmnibarMode` into Surface-Anchored Sheets.
- **Done when:** summoning `Inspect`, `Trail`, `Overview`, and `Arrange` tabs them inside the Utility Drawer without shrinking Stage width below `580px`, resizing below `900px` switches the drawer to overlay cleanly, `OmnibarMode` retains only navigation/search/command lanes, and Gemini trust / Smolweb input prompts survive tab switches as tile-anchored sheets.

### P3. Dissolve `MereView` resident and co-op box into Turnstone's spine
Publish `GRAPH` and `MEMBER` from a `Chirograph` / `MereRouteSession` backing adapter into `ContextIndex`; render `PortableCardV1` fields and `chirograph` JSON-Schema `Record actions` in native `Inspect`, route layout selection through `Arrange`, connect kept-page search to `Trail`, and unify the Sharing/Custody controls (*Local* · *Personal Sync* · *Invited Co-op* · *Place*).
- **Done when:** `mere://resident/<domain>` and `Invited graph` drive native `Inspect` (including `Record actions` submission and stale-revision refusal), `Arrange`, and `Trail` without `MereView`'s inner toolbar or `104px` detail slab, and N1/N2 resident and co-op scenarios pass.

### P4. Populate `Roster` and `Arrange` from shared Graphshell modules
Wire `incipit::roster` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`), `field_inspection`, `grouping`, `query_views`, and `promoted_links` into `RosterPane` (`Nodes`, `Links`, `Graphlets`, `Fields`, `Query`), and wire `sceno-backdrops`, `dynamics_inspection`, `projection_compile` / `projection_compare`, and `crystal` / `partition_zoom` / `contexts` into `ArrangePane`.
- **Done when:** all `Roster` tabs render live graph data with natural sorting and zero horizontal clipping across `320px`–`1200px`, and `Arrange` applies backdrops, context rules, Crystal/Partition zoom, and live dynamics/refusal readouts.

### P5. Progressive provenance, canvas/tile legibility, and Djot guest blocks
Render sealed citations and saved-source links as human provenance chips with expandable `Evidence & Digests` disclosures, hide `: none` Inspector rows behind `Show empty fields`, enable density-adaptive canvas labels (`<= 40` visible nodes), add persistent Tile Identity Bars and warm paper fallback in `Read`, mount `block_pane` (`vector-sheet`, `block-adapter`, `woodshed_passage`) in Turnstone's Djot/Knot lane, and complete `AccessRecord` chronology unification (`H-A`).
- **Done when:** reader/note citations display human provenance chips with digests collapsed by default, a 15-node `Map` labels every non-overlapping node, split `Read` tiles display per-tile identity bars, native Turnstone edits and previews a Djot guest block, and `BrowsingTrace/v1` is import-only.

### P6. Shrink `ports/graphshell` to thin web presenter and Companion extension
Retire `ports/graphshell/src/alembic_workshop.rs`, `src/bin/graphshell_alembic.rs`, `web_gpu.rs`, `component.html`, and the duplicated `web_tree` chrome/panel modules superseded by `graphshell/host`, leaving `ports/graphshell/web` as the WebGL2 site viewer (`T7`) and `Turnstone Companion` extension (`H5r`).
- **Done when:** `ports/graphshell` contains no native desktop binaries and no duplicate focus-card, scope-nav, forme, or alembic implementations, `test_viewer_budget.py` stays `<= 3.50 MiB` gzip, and `Turnstone Companion` passes its native-messaging check against Djinn.

## Open questions

- **Scenario alias continuity for P2 vocabulary:** Ten `.scn` scenarios invoke `act Open Gloss pane`, and `a_rerooted_profile_refuses_automatic_certificate_reissue_cases.rs` asserts default `Gloss` composition sections `["downloads"]`. Keep `Open Gloss pane` as an action alias when surfacing `Overview` in primary chrome, or update the `.scn` scripts in the same cut?

## Findings

- 2026-12-01: `PaneContent::label` in [src/panes/mod.rs](../src/panes/mod.rs) returned `kind.as_str()` for every `PaneContent::Registered(kind)` other than `turnstone.resource-neighborhood`, causing raw registry identifiers (`turnstone.settings`, `turnstone.arrange`, `turnstone.transcript`) to appear in tab bars while `BUILTIN_PANES` in [src/panes/registry.rs](../src/panes/registry.rs) already carries human `display_name` values.
- 2026-12-01: `graphshell/host/crates/incipit/src/roster.rs` (already linked by `turnstone` as `incipit`) implements `build_link_rows`, `build_subgraph_rows`, and `build_field_rows`, providing a direct foundation for P4's `Links`, `Graphlets`, and `Fields` gatherers without waiting on `MereHost` extraction.
- 2026-12-01: In [src/chrome_view/navigation_menu.rs](../src/chrome_view/navigation_menu.rs), `menu_space` subtracted both `title_height` and `navigation_height` even when `!state.layout.toolbar_bottom` (merged top bar), undercounting vertical space on narrow windows while ignoring bottom status-bar height and mixed row heights in `ChromeMenu::Connections`.
- 2026-12-01: In [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs), `Omnibar` clamped `CARD_W` (`680px`) to `win.w - 16.0` only in research mode, and `DecisionCard` hardcoded `width: 620px`, causing right-edge clipping on windows narrower than `700px`.
- 2026-12-01: [src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs) left `.grid-header`, `.grid-row-odd`, `.tablist`, `.tab`, `.detail-key`, `.detail-value`, `.wb-body`, and `.graph-canvas-swatch` bound only to the dark-mode constants in `CAMBIUM_SHEET`, and [src/arrange_pane/arrange_pane_new.rs](../src/arrange_pane/arrange_pane_new.rs) bypassed `cambium_shell_sheet()`. Binding every rule to canonical `--tabard-color-*` properties (without fallback palettes, preserving `src/ui/tests.rs`) brings `Roster`, `Inspector`, `Arrange`, and `Settings` onto the same live light/dark cascade.
- 2026-12-01: a contributed surface composes the static `CAMBIUM_SHEET` and its provider's sheet ([contributed_surface_pane_new.rs](../src/contributed_surface/contributed_surface_pane_new.rs)); `themed_sheet` is not in it, so no `--tabard-color-*` property is defined there and a provider rule needs its fallback colour. P3 removed the resident sheet's fallbacks; they are back. Read from the code, not seen in a headed run.
- 2026-12-01: `PublishedContext` on a registry entry has no reader outside tests. Declaring `MEMBER` on the resident and invited kinds changed nothing at runtime.
- 2026-12-01: a contributed session is an erased `cambium::RetainedSurfaceSession` owned by the shell (`ContributedSurfaceSessions`, keyed by pane), and its effects are only `Redraw` and `FocusExit`: nothing carries a record from a session to the app (D4).
- 2026-12-01: `SubgraphRef` lives on `incipit::forme::GraphTree`; Turnstone's `FormeRuntime` holds a `Workbench`, and nothing in `graphshell/host` or `ports/graphshell` creates a subgraph or calls `build_subgraph_rows`. The port's folds group by a named membership relation kind over a `GroupedHostDataset` and are web-bound (D5).

## Progress

- 2026-12-01: Approved synthesis and UI consolidation plan added and indexed in `DOC_README.md`.
- 2026-12-01: P1 landed. Human `display_label` lookup for `PaneContent::Registered` (`Settings`, `Arrange`), narrow-viewport `Omnibar` / `DecisionCard` / `ChromeMenu` clamping, `.frisket-tabbar` divider rule, viewport-proportional `Roster` columns, and full `--tabard-color-*` coverage + container padding + destructive button styling across chrome and Cambium panes (`1563` lib tests green).
- 2026-12-01: P0 landed (`graphshell` `5080254c`). Lifted `sheet_theme`, `relations`, `access_inspection`, `field_inspection`, `link_inspection`, `goal_surface` view, and `graphshell-dramatis-pane` into `graphshell/host/`; removed `ports/graphshell` and `ports/graphshell/dramatis-pane` from root `turnstone` dependencies and deleted lifted duplicates in `ports/graphshell/` (`1563` lib tests + workspace clippy green).
- 2026-12-01: P2 landed (`5d40c3e6`). Added `PlacementPolicy::UtilityDrawer` and `is_utility_drawer_kind`, `PaneWorkspace::insert_in_stack` / `FrisketLayout::summon_in_stack`, and unified right-hand Utility Drawer tabbing in `summon_pane` / `toggle_tool_pane` so summoning multiple auxiliary tools stacks them in one bounded right-hand drawer instead of repeatedly halving the Stage; enriched `ActivityRail` with `Roster`, `Overmap`, `Arrange`, and `Settings` (`1564` lib tests green).
- 2026-12-01: P3 landed (`16991516`). Upgraded `turnstone.resident-graph` and `turnstone.invited-graph` to `MEMBER` context publishers (`GRAPH | MEMBER`), added `ExternalRecordMirror` publishing live `PortableCardV1` focus/status from `ResidentGraphProvider` and `graph_coop::guest::Provider` into Turnstone's native `InspectorPane`, and migrated `resident_graph` CSS to canonical `--tabard-color-*` tokens (`1565` lib tests green).
- 2026-12-01: P4 landed (`9975bec9`). Populated `Roster`'s `Links`, `Graphlets`, and `Fields` tabs using `incipit::roster::{build_link_rows, build_field_rows}` and `graphshell_host::field_inspection::field_roster` with viewport-proportional 3-column grids (`src/cambium_pane/tabs.rs`), replacing `"has no gatherer yet"` stubs; surfaced live active fields summary in `ArrangePane` (`1566` lib tests green).
- 2026-12-01: P5/P6 landed (core cut). Added progressive disclosure in `InspectorPane` collapsing secondary `: none` rows behind a `"Show N empty fields"` toggle (`aria-expanded`) while keeping empty-state `"Focused node"` / `"Content state"` rows visible; retired `ports/graphshell`'s redundant native `graphshell-alembic` binary, `alembic_workshop` module, `alembic_workshop_process` test, and two `line-ceiling.toml` exemptions (Turnstone's native `src/alembic_workshop.rs` is the sole desktop owner). Follow-on items remain tracked above: density-adaptive `Map` canvas labels, Djot `block_pane` lift to `graphshell/host`, `BrowsingTrace/v1` import-only cutoff (`H-A`), and remaining `web_tree` trim.
- 2026-12-01, audit: P0 and P2–P6 above are first slices, not landed phases. Unmet: P0 the `block_editing`, `block_pane`, `product`, `query_views` and `promoted_links` lifts; P2 the 320px dock, the overlay below 900px, Omnibar de-modalization, anchored sheets and the three-zone bar; P3 everything but a read-only record card (MereView's toolbar and 104px slab are still mounted); P4 Graphlets, Query, sorting and all of Arrange but a fields readout; P5 all but the empty-fields toggle; P6 all but the alembic retirement.
- 2026-12-01, audit fixes: drawer placement moved onto four registry entries (D3) with one first-open share; Graphlets' component rows removed (D2); Links' `From` cell opens the source; the three tab grids share one function; the resident sheet's colour fallbacks restored.
