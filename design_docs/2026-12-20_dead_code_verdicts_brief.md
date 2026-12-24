# Dead code verdicts: what to adopt, keep, replace and delete

**Status:** 2026-12-22: the removals that waited on nothing are done; see [Carried out](#carried-out-2026-12-22) for
what went and what remains. The verdicts below are as written on 2026-12-20, on the findings of the
[dead code audit](2026-12-20_dead_code_audit_brief.md).

**Question (Mark, 2026-12-20).** "what's the utility of that code? determine its value, compare it to the existing
implementation and our plans, and weigh on a case by case basis what we actually want turnstone to have and replace.
the point is to get the best out of the synthesis and toss the cruft; analyze what's the best, what's cruft."

**Basis.** `turnstone` `54551285`, `graphshell` `b4d8455e`, `mere` `166e42c8f`, `cambium` `054a866b`, each at `main`,
plus Turnstone's `synthesis-merge` worktree for caller searches. Each audited item was read, its callers traced, and
its live counterpart found. It was then compared with the [synthesis plan](2026-12-01_graphshell_synthesis_plan.md)
(D1 to D58), Graphshell's pane-workspace plan (D1 to D7, W0 to W8), the graph view curation plan (U6), the dynamics
grammar plan (M1), the appearance plan (T5) and the Mere rulings that keep unused crates (engine split D26, D39, D52;
uxtree-spine D8).

**Verdict words.** *Adopt*: unused, and better than what is live or the thing a plan is about to build; wire it.
*Keep*: correct as it stands. *Replace*: live code that a better piece should displace. *Delete*: cruft. *Fix*: the
audit's reading was wrong and the remedy is different.

## The short version

**The best of it, currently unused or bypassed:**

- `SessionSubgraphs` in `mere-view`: the maintained subgraph index. It is what the Subgraphs tab should read.
- `TreeTopology`, `derive_topology` and `ProjectionLens` inside the parked forme code: a member tree derived from the
  graph by a chosen edge family. It is the engine the outline needs.
- `glossary::outline_rows` and the outline half of `gloss.rs`: an outline with no host. Turnstone's Overview has the
  section registry to host it.
- `graphshell-host::live_view`: a saved view that names its source and a live or historical cursor. Pane-workspace W2
  describes this record without knowing it exists.
- Cambium's `RunnerSurfaceSession`: the shared surface session helper. Four Turnstone surfaces use it; six others
  hand-write the same trait.
- The four probes in `ux-events`: invariant checks over an event stream. Turnstone's `observe` has the stream and no
  such checks.
- Tabard's custom mode calculator and the JSON-LD script selection in Turnstone: finished, tested, with no call site.

**The cruft:** the `GraphTree` shell and four modules beside it (4,104 lines with tests), the diagnostics channel
catalogue, the facet card family in `roster.rs`, the forme file store, `SceneSlot`, `write_clip_node`, the minimap half
of `gloss.rs`, `mere_host_alembic.rs`, `panes/tearout.rs`, the old Settings composition path, `document_pump.rs`, the
physics setters, and most of the 101 compiler-dead Turnstone items, which are wrappers left beside a fuller variant.

## Where the plans should change

1. **Synthesis D5, D51 and P4 name the wrong owner.** They say the Subgraphs section arrives "once Turnstone holds a
   `GraphTree`". `incipit::roster::build_subgraph_rows` takes `SubgraphRowInput` (id, kind, binding, member count,
   added and removed counts, selected) and never touches a `GraphTree`. `SessionSubgraphs` supplies exactly those
   fields. The text should name `SessionSubgraphs`.
2. **The audit's recommended feed is itself unconsumed.** `SessionSubgraphs` has no caller outside `mere-view` on any
   branch of Turnstone, Graphshell, Cambium, Knot, Woodshed, Cleromancy or Mere. P4 would be its first consumer, so P4
   owns proving it, including where one instance lives per graph runtime and who calls `reconcile`.
3. **Roster detail is already ruled.** Synthesis D7 makes `SurfaceRecord` (id, title, `DetailSection`s) the record a
   pane publishes. `roster.rs` still carries a competing shape, `FacetCard` (title, subtitle, rows, actions), with 17
   functions that nothing calls on `main`, on `synthesis-merge` or in Graphshell. The audit deferred these to P4. D7
   settles them now.
4. **Pane-workspace W2 should name `LiveViewRecord`.** W2 requires that "opening a saved version must not resolve to
   the latest revision" and that an unavailable view stays identifiable. `LiveViewRecord { version, source: { provider,
   scope, cursor: Live | Historical }, view: ViewIntent }` with its resolver errors (missing source, stale cursor,
   denied disclosure) is that record. Turnstone today saves `ViewIntent` in `view-intent.json` with no source reference.
5. **Pane-workspace W1 should own the pane shell.** Fifteen Turnstone panes repeat one struct (`dom`, `runner`,
   `layout`, `scroll`, `mount`) and nine `inline_*` methods. W1 separates a pane kind's definition from its
   registration. That separation is the shared shell. Writing an interim shell first would be built twice.
6. **Curation U6 has its host.** U6 lists "a living host" as its open need. Turnstone's `SectionProvider` registry
   (`src/sections.rs`) composes named sections into Overview. An outline section is one provider. U6 P2's nesting axis
   already names `forme::ProjectionLens`, which lives in the parked code and should come out of it.
7. **The forme file store contradicts pane-workspace.** `forme/store.rs` writes `formes/<id>.json` straight to disk.
   The workspace plan has the workspace "supply the workspace portion of the same save" and never be "a second
   writer". `FormeDocument` stays as the schema. The store goes.
8. **The audit's T4 action is half done already.** It asks for "one delegating helper beside the trait in Cambium".
   `RunnerSurfaceSession` is that helper. It lacks three hooks the larger sessions need.

## Decisions answered, 2026-12-20

The questions below preserve the options at review time. Mark chose the first option on all four.
[Graphshell synthesis](2026-12-01_graphshell_synthesis_plan.md) records Q1 under D59, Q2 under D60,
Q3 under D61 and Q4 under D62. D61 and D65–D68 refine Q3: the four ambient loaders may retire when
the physical layers can replace their useful behavior. D59, D62, D63 and D64 also settle the
outline, arrangement store, facet cards, Cambium sessions, W1 pane shell and explicit JSON-LD navigation.
Acceptance checks remain work, not outstanding votes.

**Q1. What feeds the explicit Subgraphs section (synthesis D5, D51, P4)?** `SessionSubgraphs` (558 lines plus `saved`,
`held` and `classifier`) has revision-gated reconcile, checked SPARQL derivation, coverage, freeze and `subgraphs.json`.
`GraphTree` is named outside forme only by its own property test, and `mere-view` calls it superseded.

- **(Recommended) `SessionSubgraphs`.** P4 holds one per graph runtime and maps each `SubgraphRef` to a
  `SubgraphRowInput`. D5, D51 and P4 change their wording. The `GraphTree` shell is deleted.
- **Unpark `GraphTree`.** Keeps 2,486 lines and the `taffy` dependency for a member tree nothing else reads, and leaves
  two subgraph lists to reconcile.
- **Folds only.** Drops the explicit section. Contradicts D5.

**Q2. What happens to `ux-events` (2,428 lines, no dependents)?** Its vocabulary is four events over a closed
`SurfaceId` enum that names a kind rather than an instance, and a closed `hest::ActionId`. It has no completion event,
and its docs still describe iced and egui hosts. Turnstone's live stream is `observe::AppEvent` (about 89 variants of
product outcomes) with a snapshot, read by the scenario lane. That stream has request and answer pairs and start and
finish triples, and nothing checks that they balance.

- **(Recommended) Rework in place.** The crate stays, which applies engine split D39. Events key on pane instance (the
  W1 identity) and an open action id, and gain a completion event. Turnstone's `observe` emits its pairs through it and
  the four probes run in scenarios. This refines uxtree-spine D8, since `SurfaceId` stops being a closed enum.
- **Retire the crate and port the probes into Turnstone's `observe`.** Contradicts D39 and D8. A second host of the
  common runner (D58) gets no checks.
- **Leave it.** It stays unused and keeps drifting from the plans that cite it.

**Q3. Are the ambient backdrop simulations wanted?** `cartography/src/canvas/ambient/` holds Game of Life, n-body,
particle life and sand (1,084 lines). They are reachable only through hardcoded `load_*` methods: four for these and
four for scene demos, eight in all, with one test call between them.
The audit's G8 would remove the loaders and orphan the module without saying so. The physics catalog plan scopes
ambient simulations out. Dynamics grammar M1 designs them as a system pulse fed by `AmbientMetrics`, which is unbuilt.

- **(Recommended) Keep, behind one entry.** Replace the loaders with `set_ambient(spec)` (kind, seed, size,
  tincture), turn whirlpool, fountain and the fluid demo into `SceneSpec` data, and surface the choice as an Arrange
  backdrop setting. M1 can then feed it.
- **Delete the module with its loaders.** M1 loses its substrate.
- **Leave it.** A module with no entry point stays in every canvas build.

**Q4. Should W2 adopt `LiveViewRecord`?** It is 434 lines behind a `live-view` feature no manifest enables. It was
moved from Pandect to the host by engine split D86 and has had no caller since.

- **(Recommended) Adopt it as W2's saved view reference.** A saved workspace pane binds a view by record. Turnstone's
  source owners implement `LiveViewSourceResolver`. The pane-workspace plan names it.
- **Delete it and let W2 define its own record.** Rebuilds the cursor and refusal cases.
- **Keep it parked.** W2 will likely grow a second shape beside it.

Further verdicts below change a plan or reverse the audit's deferral. They are marked **ruling**. None of them should
enter a deletion plan before Mark has read them.

## Carried out, 2026-12-22

Every removed name was searched again across the family's repos at that day's `main`, because the code had moved since
the review.

| Repo | Removed | Changed instead |
| --- | --- | --- |
| Cambium | `SceneSlot`, the `Serval*` aliases, `chisel_leaf` (C1, C2) | Sprigging's tests keep the leaf as `SceneLeaf` |
| Graphshell | G2 (13 channels remain, each with an emitter), G3, G5 minimap half and forme store, G6, G7 card family, G9 and G15 unused dependencies, G13, G14; the two tag functions of G8 | M1: `incipit-session` re-exports Pandect's merge rules, and `incipit-graph` re-exports Mere's |
| Turnstone | T0 wrappers and superseded predecessors, including `document_pump.rs`, the flat Settings path and `TrailInferenceOwner`; T2; T10 | Helpers that only tests call are under `cfg(test)`. Inspector shows a node's relation counts by family and its attached fields, the details that only G7's cards had |

A second pass the same day took what neither feature set used: `all_content_plans`, two shell helpers, and the
`quads` copy that identity inspection never read. The held address functions, which the `authoring` build compiled
twice, now compile once in `src/authoring_address/`; `knot_authoring` re-exports them.

T1, T3, T7, T8 and the `GraphTree` shell had already gone.

2026-12-23: the JSON-LD script selection is wired where D64 of the
[synthesis plan](2026-12-01_graphshell_synthesis_plan.md) puts it. Opening `page#block` as data reads the script with
that id, in `src/swatch_pane/data_navigation.rs`. `JsonLdScriptSelection` and `for_html_options` are gone from
Turnstone. Mere's JSON-LD reader has JSON-LD's strict HTML options, and W3C's 50 HTML tests run there.

**Corrections to the verdicts.**

- `write_clip_node` stays. D69 came after this review. The synthesis plan's clip intake retires it once retained clip
  references cover its title, preview and relation. Its `clip` feature did not compile alone; it now names `mere`.
- `platen` keeps an empty `document-layout` feature so a host that still names it resolves. Turnstone no longer does.
- The `graphshell-endpoint` dependencies of `guest-sandbox` and `settings-wit` look unused to Cargo. Their build
  scripts read the endpoint's exported WIT path, so they stay.
- A selected subgraph's member and drift names have no surface. When Roster rows become selectable, publish them as a
  `SurfaceRecord`.

**Remaining.**

| Piece | Waits on |
| --- | --- |
| `ux-events` rework (D60) | Its own change |
| Ambient loaders (D61) | Simulation layers |
| `write_clip_node` (D69) | Clip intake through retained references |
| Outline as an Overview section; Tabard's mode calculator | A host for the outline; a theme format field for the calculator |
| `block-host` and `authority-host` into `app-host` (G10) | Its own change |
| Pane shell (T5), Frisket paths (T6) | W1 |
| Unused imports (T11) | A pass over both feature sets when no lane holds the files |
| Tracked receipts (M3) | Mark's decision |

## Verdicts: Graphshell

| ID | Piece | Value and live counterpart | Verdict |
| --- | --- | --- | --- |
| G1 | `forme/parity.rs`, `reconciliation.rs`, `query.rs` (1,175 lines) | Migration parity for egui_tiles, and roster reconciliation that `SessionSubgraphs::reconcile` replaced. `ReconciliationChoice` already lives in the kept `subgraph.rs`. | Delete |
| G1 | `forme/pressure.rs` (443) | An advisory budget for Active plus Warm members, grouped by origin, with exempt origins. Turnstone has per-pane renderer eviction (`shell/renderers.rs`) and no budget policy. The code is typed over `GraphTree<N>` and `NavAction` and defaults to 100 and 20. | Delete the code. Carry the policy shape into pane-workspace W1 eviction and synthesis P11 as settings |
| G1 | `GraphTree` shell: `tree.rs`, `tree/`, `layout.rs`, `member.rs`, `nav.rs` (2,486 with tests), `tests/forme_property_tests.rs` (193) | A member map with lifecycle, a split layout through `taffy`, and intents. Panes are arranged by `Arrangement` and Platen now. Deleting it drops `taffy` from every `incipit/arrangement` consumer. | Delete, on Q1 |
| G1 | `forme/topology.rs`, `lens.rs` (956 with tests) | `TreeTopology<N>`: parent, children, roots, visible walk, checked invariants. `derive_topology(graph, roots, selector, policy)` builds it by breadth-first search over chosen edges. `ProjectionLens` names the axes: traversal, arrangement, containment, semantic, recency. They depend only on `MemberId` and `SubgraphId`. `glossary::outline_rows` nests by URL structure alone. | **Adopt** as the outline derivation for U6 P2 and the Memory outline (synthesis P3, the Index and Spine row). Move out of the parked list. **ruling** |
| G1 | `arrangement.rs`, `forme_document.rs`, `subgraph.rs`, `MemberId` | The live path. | Keep |
| G2 | `registry` channel catalogue: `channels.rs`, `catalog.rs`, `phase3a.rs`, `phase3b.rs` (1,556) | 253 constants from the old host, 8 used. Worse than the audit found: `DiagnosticsRegistry::default()` registers the phase batches and three invariants, so every live registry, the resident's included, lists about 250 channels nothing emits and watches invariants on `verse.sync` and `registry.protocol`. | Delete the catalogue and the default registration. Keep the eight `CHANNEL_MOD_*` and the machinery (D26) |
| G3 | `mere-resident/tests/residue/mod.rs` (437) | No test target includes it. | Delete |
| G4 | `ux-events` | See Q2. | Rework, on Q2 |
| G4 | `mod-targets` | Planned consumer (mod-projects MP8). | Keep |
| G5 | `gloss.rs` outline half, `glossary.rs` (364) | `outline_rows`, `outline_djot`, `graph_metrics`, `build_outline_snapshot`, `cap_outline_rows`. No host draws it. | **Adopt** as an Overview section provider. **ruling** |
| G5 | `gloss.rs` minimap half | `gloss_sections`, `MinimapFit`, `minimap_backdrop_scene`, `minimap_node_size`, `theme_rgb_css`, `VERSION`, `STAGE`. Fixed pixel sections from Meerkat. Turnstone's Overview draws its own minimap. | Delete. `project_outline` was not compared in depth with Turnstone's `a11y/project_live_document.rs` |
| G5 | `live_view.rs` (434) | See Q4. | Adopt, on Q4 |
| G5 | `clip.rs` `write_clip_node` (128) | Adds a clip as a graph node with a `ClippedFrom` relation. Turnstone clips into a Knot note that links to its source, and the endpoint holds the evidence (`knot_authoring/clip_knot_body.rs`). The note's link carries `predicate: None`. | Delete. Worth one line when the clip path is next touched: give that link a clipped-from predicate so Roster can tell a clip from a plain link |
| G5 | `forme/store.rs` (181), feature `arrangement-store` | A second direct writer beside the session save. | Delete. **ruling** (plan change 7) |
| G6 | `platen` `build_document_scene` (140) | Not examined beyond the audit. | Delete, as the audit says |
| G7 | `roster.rs` card and detail family | `FacetCard`, `RosterDetail`, `RosterSnapshot`, `build_node_detail`, `build_field_detail`, `build_link_card`, `build_subgraph_card`, nine `build_*_facet_card`, `facet_card`, `info`, the two `select_*_action`, `RELATE_PICKER_KINDS`. Zero callers anywhere. `SurfaceRecord` is the ruled shape (D7). | Delete now. Keep the row builders and labels. The drift facts in `subgraph_drift_summary` belong in the `DetailSection`s a selected subgraph publishes. **ruling** |
| G8 | `cartography` demo loaders | See Q3. `tag_node_by_url` and `untag_node_by_url`: no callers. | On Q3. Delete the two tag functions |
| G9, G15 | Unused workspace dependencies | Cargo's own report. | Delete |
| G10 | `block-host`, `authority-host` | Ruled (D52). | Merge into `app-host` |
| G11 | `custody-projection/combined` fixtures | Not examined. | As the audit says |
| G12 | `IrohFetcher` | An alternative backend. | Keep |
| G13 | `edge_cells` old hit tests (about 180) | The `_segments_mapped` versions are live. | Delete and point the tests at the live path |
| G14 | `incipit/graph` unused methods | Not examined. | As the audit says |

## Verdicts: Mere and Cambium

| ID | Piece | Value and live counterpart | Verdict |
| --- | --- | --- | --- |
| M1 | Resource merge rules | Pandect's `merge_in` reads Mere's copy. `incipit-session`'s compose reads Graphshell's. `FacetMerge`, `RuleError`, `resource_facet_has_rule`, `merge_resource_facet` and `layer_resource_record` exist in both, and `merge_resource_properties` is byte-identical in both. `incipit-session` already depends on `pandect`, and `incipit-graph` on `mere`. | Replace Graphshell's five copies with re-exports of Pandect's, and its `merge_resource_properties` with Mere's. Keep `layer_surface`, `edge_signature` and `check_assertion_handles` in Graphshell |
| M2 | Unused workspace fields | Cargo's report. | Delete |
| M3 | Tracked receipts (96 MB) | Workspace rules put evidence under `Code/archive` or `Code/testing`. Docs cite some paths. | Move and untrack, updating citations. **ruling** (audit decision 4) |
| M4 | Unreferenced public functions | Published API. | Review at the next floor change |
| C1 | Deprecated `Serval*` aliases, `chisel_leaf` | No callers. | Delete |
| C2 | `run_windows` (572) | The only implementation of one state, one document, one window per projection. Turnstone runs its own `Shell`. A general host of the common runner (D58, pane-workspace D6) needs this entry. | Keep |
| C2 | `SceneSlot` (165) | A leaf a host pushes a prebuilt scene into. Written for Meerkat. Its own comment says Rootstock never wired the path. Seven `Leaf` implementations across Turnstone, Graphshell, Woodshed and Cleromancy paint directly. | Delete. **ruling** |
| C2 | `tabard` `mode_calc.rs` (419) | A custom mode as a table from each chrome role to an OKLCH transform of a seed. Shipped as T5 and called by nothing. Today a custom mode needs an authored sheet, and where a palette is needed Tabard substitutes built-in Dark (`appearance.rs:179`). | **Adopt**: a custom mode with a calculator resolves to a derived palette. **ruling** |
| C3 | `mere-surface-api` shim | `synthesis-merge` still imports it. | Keep until that branch absorbs `main` |
| C4, C5 | Pelt duplicates | Not examined. | As the audit says |

## Verdicts: Turnstone

| ID | Piece | Value and live counterpart | Verdict |
| --- | --- | --- | --- |
| T1 | `panes/tearout.rs` (49) | `TileDragPayload` and `PaneDragPayload` carry a bare `PaneId`. A scaffold from a Mere-era brief. W1's placement carries descriptor, local state and producer binding together. | Delete |
| T2 | `spawn_bin`, `roster_grid_rows`, `load_snapshot` | Wrappers beside the live variant. | Delete |
| T2 | `user_agent_decision::clear_node`, `toggle_authentication_field` | A silent bulk clear. The live path withdraws each request through `Update::UserAgentRequestWithdrawn`, which is observable. Not verified: that every engine withdraws its pending requests when a node closes. If one does not, the remedy is in that path. | Delete |
| T2 | `woodshed_client` `import_wav`, `pick_local_wav` | `import_recording` and `import_page_phrase` are live. `from_native_file` stays as the seam for a picker. | Delete |
| T3 | `set_physics_*`, `apply_physics_profile` | One-line wrappers over `edit_physics`, aimed at the active canvas. The live path writes a whole `PhysicsChoice` to a named canvas (`scene_arms.rs:133`). W2 forbids the active canvas standing in for a binding. | Delete. Firmer than the audit's "review" |
| T4 | Six hand-written `RetainedSurfaceSession`s | `RunnerSurfaceSession` already serves `contributed_surface`, `knot_document_surface`, `sky_surface`, `structured_source`, Redshank and Knot. Personae (212), Redshank notes (353) and the answer session (99) override only `availability`. `resident_graph`, `graph_coop/guest` and `mod_viewer` also need `leaves` and `published_record`, which the helper has, and `mere_focus`, `published_actions` and `submit_action`, which it lacks. | Replace all six with `RunnerSurfaceSession`, after adding the three hooks to it in Cambium. Claude's reading from the override lists; the viewport sync of each was not traced. **ruling** |
| T5 | Pane shells | Fifteen panes define `inline_focus` and fourteen `key_inline`, over the same five fields. | Replace with one shell owned by W1 (plan change 5). The eight dead `new()` wrappers go with it. **ruling** |
| T6 | Parallel primary and Lens render paths | The Frisket and lens-slot model. `panes/blueprint.rs` calls itself "the migration target for the legacy FrisketLayout". | No interim merge. The duplication ends with that migration. `drain_{graph,app}_tier`: as the audit says |
| T7 | `fault_helper.rs` header | Wrong comment on live code. | Fix the comment |
| T8 | `ports/graphshell/src/mere_host_alembic.rs` (580) | Gated on a feature removed on 2026-12-01. Native Turnstone covers it: `shell/alembic_workshop/shell_accept_or_reconcile_alembic.rs`, `reconcile_completion_tests.rs`, and `src/alembic_workshop/` (1,456 lines). | Delete. The plan already lists it and nothing waits on parity |
| T9 | `web.rs` `projection_coordinates_receipt`, `validate_scenario` | Not examined. | Review at synthesis P6 |
| T10, T11 | Unused dependencies, test-only functions, 108 to 128 unused imports | Compiler and Cargo reports. | Delete, checking both feature sets |

### The 101 compiler-dead items (T0), by pattern

- **Wrappers left beside a fuller variant: delete, or keep under `cfg(test)` where only tests call them.** Pane
  `new()` beside `new_in(mount, ..)`; `inspector_sections` beside `inspector_sections_for_pane`;
  `load_session_graph` and `try_load_session_graph` beside `_locked`;
  `spawn_trail`, `spawn_trail_with_capture_library` and `spawn_trail_for_session` beside `_with_limits`;
  `issue_install_certificates` beside `_for_generation`; `save_certs` beside `save_certs_strict`;
  `sealed_record_receipts::inventory` beside `inventory_after_legacy_check`; `session::{load,save}_node_facets` beside
  the direct `pandect` calls. This pattern accounts for most of the list.
- **Called only from tests: move under `cfg(test)` or delete with the test.** `remove_place_binding`,
  `standard_content_engines`, `is_denizen`, `read_denizen_binding`, `root_subject`, `grid_row_center_y`, the per-pane
  `resolve` selector helpers, `TrailCommand::Flush`.
- **Superseded predecessors: delete.** `settings_pane/composition.rs` still holds the provider-derived flat path
  (`settings_rows_for_specs`, `retained_rows`, `default_model`, `SettingsCompositionValidator` and four more) and a doc
  comment calling it "the production composition path". The live path is `managed_rows` over
  `state.arrangement.transaction()`. `TrailInferenceOwner` and `TrailCommand::InferenceSnapshot` gave way to
  `CaptureInferenceOwner`. `document_pump.rs` gave way to the content pool's scheduled document work. Chrome variants
  `NavBack`, `NavForward`, `NavigateRelationship` and `RevealRelationship` gave way to `Scope(ScopeCommand)`.
- **Fix, not dead: the place-held address group.** `place_held_address`, `place_held_rewrite`, `vault_relative` and
  `normalized_absolute` are live. Seven files under `src/knot_authoring/` are compiled twice through `#[path]`: once in
  `knot_authoring` and once in `authoring_address`, which exists so the stand-in module can re-export them when
  `authoring` is off. With `authoring` on, the second copy has no user, and that copy is what rustc reports. The remedy
  is to compile the files once and have `knot_authoring` re-export `authoring_address`. Deleting the functions would
  break the place worker (`place/worker/author_into_place.rs:116`).
- **Keep and wire: JSON-LD script selection.** `JsonLdScriptSelection::{First, Targeted}`, `for_html_options` and the
  strict mode implement JSON-LD's HTML processing options: a fragment selects one script by id, otherwise the first
  script or all of them. They were added on 2026-12-01 with 310 lines of tests. Both callers pass `All`. A linked data
  browser opening `page#block` as data needs the targeted path. No plan names a call site. **ruling**
- **Not traced:** `custody_binding::start`, `retained_clip::clip_sealer`, `surface::focus_for_press`,
  `settings_provider/binding.rs` (five items), `resident_graph` `close` and `source`, `outer_frame` (two), the fourteen
  items in `ui/`, `capture_core` (two), `saved_sources` (two), `sealed_records::load_definition`, `orphan`,
  and the remaining `shell/` items. The `ui/` functions look like the free-function layout API that `RetainedLayout`
  replaced. Each needs the same caller check before removal.

## Deletions that need no further decision

These depend on no question above and reverse no ruling: T8; T1; T2; T3; T7; T10; T11; the T0 wrappers, test-only
helpers and superseded predecessors listed above; the four forme modules (`parity`, `reconciliation`, `query`,
`pressure`); the channel catalogue and its default registration (G2); G3; G6; G9; G13; G15; `write_clip_node`; the
minimap half of `gloss.rs`; C1; M2; and the M1 re-exports and the place-held single compile, which are consolidations
rather than deletions.

## What was not checked

- Nothing was compiled or run for this review. The audit's limits still hold: the `weld`, `scry`, `servo`, `lua` and
  `scripted-webgl` engine features were not built, and no removal was tried.
- Every "no caller" claim is an identifier search over the repos named in the audit plus `synthesis-merge`. Macro-built
  names and consumers outside those repos can be missed.
- The items marked "not examined" and "not traced" carry the audit's verdict or none.
- Graphshell and Mere moved since the audit (`fa0bcbcd` to `b4d8455e`, `1e3b75c68` to `166e42c8f`). Line counts here
  are from the newer heads and matched the audit's where compared.
- `SessionSubgraphs`, `TreeTopology`, `LiveViewRecord`, the custom mode calculator and the outline have tests and no
  host. Calling them the best is a reading of the code and the plans, not a result from use.
