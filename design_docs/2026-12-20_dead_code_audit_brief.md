# Dead and redundant code audit: turnstone, mere, cambium, graphshell

**Status:** Historical audit, 2026-12-20. Nothing was removed during this review.
See the [answered verdicts](2026-12-20_dead_code_verdicts_brief.md#decisions-answered-2026-12-20)
and [synthesis D59–D68](2026-12-01_graphshell_synthesis_plan.md) for the subsequent rulings.

**Question (Mark, 2026-12-20).** "dead and redundant code audit?"

**Scope.** The default taken: `turnstone` `e350203e`, `mere` `1e3b75c68`, `cambium` `054a866b` and `graphshell`
`fa0bcbcd` (contract crates and `host/`), each at `main`. Genet, Netrender and the wgpu interop crates were not audited.

**Method.** A static index of Rust identifiers over these four repos and the siblings that consume them (Cleromancy,
Distillery, Dramatis, Eidetic, Gemot, Genet, Inker, Isocosm, Knot, Retinue, Woodshed and Murm among them), followed by
reading the candidates and checking them against the plans, and compiler checks of all four repos. The main removal
candidates were also searched for on the unmerged `synthesis-merge` (Turnstone) and `synthesis-lifts` (Graphshell)
branches. Search those branches again before removing anything else.

**Limits.** See "What was not checked". Identifier counts can miss macro-built names and consumers outside the index.

**Actions.** *Remove*, *merge*, *keep* (with the reason), or *decide* (Mark's call).

## Decisions needed

1. **What should feed the explicit Subgraphs section in synthesis P4?** D5, D51 and P4 name `incipit::forme::GraphTree`.
   Forme's own module comment calls that machinery parked and pending removal, and `mere-view` calls `GraphTree`
   superseded: its `SessionSubgraphs` already holds `SubgraphRef` rosters without one. Recommended: feed P4 from
   `SessionSubgraphs` and remove the parked modules (G1). The alternative is to unpark `GraphTree` and remove only the
   four modules it does not need.
2. **Does `ux-events` stay?** It has no dependents in the index. Engine split D39 and uxtree-spine D8 both keep it, so
   this audit does too unless those rulings are reopened (G4).
3. **What happens to unused pieces with a design behind them?** The gloss outline, `SceneSlot`, `run_windows`,
   `live_view`, `write_clip_node`, the forme store and custom-mode chrome (G5, C2). Recommended: keep each one that an
   open plan names and remove the rest.
4. **Do Mere's tracked receipts stay in git?** They account for roughly 96 MB (M3). Current workspace rules put such
   evidence under `Code/testing/`. Recommended: move it there and stop tracking it. The history keeps its size either way.

## Where it concentrates

- Unused and confirmed: the four forme modules (G1), the channel catalogue (G2), Turnstone's private leftovers (T0) and
  a file that no longer compiles at all (T8).
- Duplicated with some risk: the resource merge rules (M1).
- Duplicated and costly to maintain: Turnstone's surface sessions and pane shells (T4, T5).

## Graphshell

| ID | Location | Finding and evidence | Confidence | Action |
| --- | --- | --- | --- | --- |
| G1 | `host/crates/incipit/src/forme/` | 5,060 of 6,119 lines, tests included, are the modules `forme.rs` lists as "Parked graphshell-era machinery". No code outside forme uses them except `tests/forme_property_tests.rs`. `parity`, `pressure`, `reconciliation` and `query` (1,618 lines) are not needed even by `GraphTree`. The remaining 3,442 lines depend on decision 1. Keep `arrangement.rs`, `forme_document.rs`, `subgraph.rs` and the `MemberId` trait. | High that it is unused; the plan conflict is real | Remove the four modules; decide the rest |
| G2 | `host/crates/system/registry/src/diagnostics/` | The old-host channel catalogue. Of 253 `CHANNEL_*` constants, 8 are named outside the crate (all `CHANNEL_MOD_*`, in the mod loader) and 50 appear only where they are defined. None of the channel strings appears as a literal elsewhere in the four repos. `channels.rs`, `catalog.rs`, `phase3a.rs` and `phase3b.rs` total 1,556 lines. | High | Prune to live channels. Keep the crate (engine split D26). The [peripheral panes design](#sources) already asks for this pruning |
| G3 | `host/ports/mere-resident/tests/residue/mod.rs` | 437 lines that no test target includes. Dramatis keeps its own copy beside the tests that use it. | High | Remove |
| G4 | `host/crates/system/ux-events`, `host/crates/script/mod-targets` | No dependents. `ux-events` (2,428 lines with tests) is kept by ruling. `mod-targets` is planned: Turnstone asks it once a target first loads mods (mod-projects MP8). | High that they are unused | Keep; decision 2 for `ux-events` |
| G5 | `mere-view/src/gloss.rs` (459 lines), `graphshell-host/src/live_view.rs` (434), `graphshell-host/src/clip.rs` `write_clip_node` (128), `incipit/src/forme/store.rs` (181) | No non-test callers. The gloss outline is open work in the graph view curation plan, U6. No manifest enables `arrangement-store`, the feature that gates the forme store. | High that they are unused | Keep gloss; decide the rest |
| G6 | `platen/src/document_scene.rs` `build_document_scene` | 140 lines, re-exported and described in the README, with no caller. | High | Remove, with its README rows |
| G7 | `incipit/src/roster.rs` | `build_node_detail`, `build_field_detail`, the `build_*_facet_card` family, `RosterSnapshot` and `RELATE_PICKER_KINDS` are unreferenced, about 200 lines. `build_subgraph_rows` is unreferenced too, but synthesis P4 will call it. | Medium: the synthesis still works from this file | Keep `build_subgraph_rows`; review the rest when P4 lands |
| G8 | `canvas/cartography` | About 44 unreferenced public items (some 330 lines), led by seven demo loaders in `canvas/nodes.rs` (`load_nbody`, `load_sand`, `load_fountain` and others). `tag_node_by_url` and `untag_node_by_url` have no callers. | High for those named, medium for the rest | Remove those named; review the rest |
| G9 | `host/Cargo.toml` and the contract workspace `Cargo.toml` | Cargo reports 34 unused workspace dependencies in `host` (the four `accesskit_*` backends, the smolnet protocol crates and `ipc-channel` among them) and 4 in the contract workspace: `graphshell-client`, `graphshell-endpoint`, `sceno-backdrops` and `tinct`. | High | Remove the entries |
| G10 | `script/block-host`, `script/authority-host` | Engine split D52 makes both features of `app-host`. They are still separate crates, and both are in use. | High | Merge, as ruled |
| G11 | `host/support/fixtures/custody-projection/combined` | Sources and generator scripts without a manifest. The Mere receipt says the generator no longer reproduces its hashes. | Medium | Decide; likely remove |
| G12 | `mere-fetch` `iroh_blob.rs` | `IrohFetcher` has no caller. It is an alternative backend, which the modular-backends rule keeps. | High that it is unused | Keep |
| G13 | `canvas/cartography/src/canvas/edge_cells/` | Rustc reports nine hit-test functions (`link_hit_test`, `links_in_rect` and their variants, about 180 lines), both `link_overlay` forms and `build_affinity_spring` as unused. The live path uses the `_segments_mapped` versions, and some old ones are still tested. | High | Remove, and point the tests at the live path |
| G14 | `incipit/graph/src/graph/` | Three `replay_*_by_ids` style methods, `dissolve_remove_node_collect_traversals`, `set_edge_semantic_predicate`, `get_node_mut`, `facets_mut` and `LogIdAsString` are unused by rustc's report. | High | Remove, or move under `cfg(test)` |
| G15 | `script/guest-sandbox`, `system/settings-wit` | Cargo reports the `graphshell-endpoint` dependency of each as unused. | High | Remove the entries |

## Mere

| ID | Location | Finding and evidence | Confidence | Action |
| --- | --- | --- | --- | --- |
| M1 | `crates/system/pandect/src/merge_rules.rs` and `graphshell/host/crates/incipit/session/src/merge_rules.rs` | The resource merge rules are copied almost line for line: a run of about 88 lines differs only in one comment. Both files say "A rule fixed here is fixed for both", which is no longer true. `merge_resource_properties` is also identical in `mere/crates/graph/engine/src/model/resource_rules.rs` and `incipit/graph/src/graph/resource_properties.rs`. A fix to one copy can now leave merge-in and codicil compose disagreeing. | High | Merge into Mere's copies, which `incipit-session` can already reach. Keep the surface rules in Graphshell |
| M2 | Workspace `Cargo.toml` | `notochord` and the `workspace.package` version and authors fields are unused, by Cargo's report. | High | Remove |
| M3 | `support/` | `support/receipts` holds 978 tracked files (63 MB) and `support/family-promotion` 876 (33 MB). | High on size | Decision 4 |
| M4 | `pandect` and the engine | A handful of unreferenced public functions, including `RecordedRevision`, `pinned_context`, `withdraw_events`, `to_jsonld_string` and `declare_and_verify`. | Low: published API | Review at the next floor change |

`propose_forgetting`, `propose_consolidation` and the image collection in `incipit-session/src/furnace.rs` look unused
but belong to the planned memory lifecycle (synthesis D55). Keep them.

## Cambium

| ID | Location | Finding and evidence | Confidence | Action |
| --- | --- | --- | --- | --- |
| C1 | `crates/cambium/cambium/src/lib.rs:302`, `tags.rs:108` | Six deprecated `Serval*` aliases and the deprecated `chisel_leaf`. No callers in the index or on the Turnstone synthesis branch. | High | Remove |
| C2 | `sprigging/src/slot.rs` `SceneSlot` (165 lines), `cambium-genet-winit-host/src/windows.rs` `run_windows` (572), `tabard` `theme/mode_calc.rs` (419) | Only their own tests or files use them. `run_windows` is described in the architecture doc and implements the one-state design. `SceneSlot` was written for Meerkat, which is retired. `chrome_from_custom_mode` has no caller. | High that they are unused | Keep `run_windows`; decide the other two |
| C3 | `crates/system/mere-surface-api` | A nine-line re-export shim. Every `main` has stopped naming it, but Turnstone's unmerged `synthesis-merge` still imports it in many files. | High | Keep until that branch absorbs main, then remove (split closeout plan) |
| C4 | `ports/pelt/desktop/workspace_viewer.rs` | `livery_a11y_node_for_tile` (`:3988`) and `reader_a11y_node_for_tile` (`:4015`) are identical. `document_action_is_current` is repeated for `TearoutWindow` (`:4421`) and `WorkspaceApp` (`accessibility.rs:36`). | High | Merge |
| C5 | `ports/pelt/desktop/static_viewer.rs`, `smoke_{windows,macos,wayland}.rs` | Session key and IME handling is repeated in `workspace_viewer.rs` (about 113 shared lines). The smoke runners share long stretches. | Medium | Merge the session handling; smoke runners are low value |

The per-crate `build.rs` and `control_sheets.rs` copies are thin wrappers over `control-tokens`. Keep them.

## Turnstone

| ID | Location | Finding and evidence | Confidence | Action |
| --- | --- | --- | --- | --- |
| T0 | `src`, listed in the [appendix](#appendix-turnstone-items-the-compiler-calls-dead) | 101 functions, methods, types and constants (about 900 lines, 78 files with the dead variants and fields) that rustc reports unused both with default features and with the service features on. 27 of the names do not occur in tests either. The other 74 also occur in tests, so some are helpers only tests call. Many are older wrappers beside a fuller variant, such as the `new` and `resolve` pairs on panes, and the free functions in `ui/`. | High | Remove, or move under `cfg(test)` where tests still need them |
| T1 | `src/panes/tearout.rs` | `TileDragPayload` and `PaneDragPayload` (49 lines) have no users, on `main` or `synthesis-merge`. | High | Remove |
| T2 | `recycle.rs:166` `spawn_bin`, `roster_view.rs:111` `roster_grid_rows`, `session_graph_file.rs:58` `load_snapshot`, `user_agent_decision.rs` `clear_node` and `toggle_authentication_field`, `woodshed_client.rs` `import_wav` and `pick_local_wav` | Each name occurs once in `src`, at its definition. Rustc confirms the first three; the others are public, so it stays silent. The first two are wrappers whose fuller variants are in use. | High, except the Woodshed pair, which may be waiting for UI | Remove; check the Woodshed pair first |
| T3 | `app/runtime_pool/graph_runtime_pool_physics.rs` | `apply_physics_profile` and several `set_physics_*` setters have no callers. | Medium: physics settings are open synthesis work | Review with that work |
| T4 | `resident_graph.rs`, `mod_viewer.rs`, `personae_surface.rs`, `graph_coop/guest.rs`, `inference_surface/`, `redshank_notes_session.rs` | Six implementations of Cambium's `RetainedSurfaceSession`. At least four repeat the same 12 or so forwarding methods to a runner, and `dispatch` is largely the same again. | High | Merge into one delegating helper beside the trait in Cambium |
| T5 | `share_reader_pane.rs`, `publish_pane.rs`, `frozen_projection_pane.rs` | The inline focus, key, text and cursor methods are copied (82 lines between the first two, 24 with the third). `transcript_pane`, `trail_pane`, `arrange_pane_new`, `settings_pane` and `inspector_pane_admission` repeat smaller pieces of setup. | High | Merge into a shared pane shell |
| T6 | `shell/render/` and `shell/lens/`, `primary_content_plan_with_rects.rs` and `lens_content_plan_with_rects.rs`, `behaviors/drain_{graph,app}_tier.rs` | Parallel primary and Lens paths with shared blocks of 20 to 54 lines. | Medium: differences look partly deliberate | Merge shared blocks when that code next changes |
| T7 | `src/trail_memory/fault_helper.rs` | Its header says "STAGED SOURCE, NOT IN THE BUILD", but `m5_inspection.rs:9` includes it. | High | Keep the code; correct the comment |
| T8 | `ports/graphshell/src/mere_host_alembic.rs` | 580 lines gated on an `alembic-workshop` feature that the manifest no longer declares, so it never compiles. `dbaa31d9` removed the feature on 2026-12-01. The synthesis plan already lists the file to retire, and nothing depends on it. | High | Remove now |
| T9 | `ports/graphshell/src/web.rs` | `projection_coordinates_receipt` (behind `dynamics-receipt`) and `validate_scenario` have no script callers. | Medium | Review at synthesis P6 |
| T10 | `ports/graphshell` | `codicil_graph` and `decode_codicil` in `product.rs` are called only by tests. Cargo reports `platen` and `tracing-subscriber` as unused dependencies. | High | Remove the dependencies; move the two functions under `cfg(test)` |
| T11 | All of `src` | 108 unused-import warnings on the default build and 128 with the service features on. An import can be needed by only one of the two. | High | Clean up, checking both builds |

`panes/legacy_bridge.rs` is live, since `workspace_stations.rs` builds blueprints through it. `distillery_w1.rs` is a
planned surface provider.

### Already owned by the synthesis plan

The [Graphshell synthesis plan](2026-12-01_graphshell_synthesis_plan.md) already schedules most of the redundancy in
`ports/graphshell`: `GraphshellApp`, the editable `TreePage`, the duplicate `web_tree` modules, the harness binaries to
move and the binaries to retire. Apart from T8, those removals wait for the parity the plan requires.

## What was not checked

- `cargo check` passed for all four repos on Windows: all targets for the Graphshell contract workspace, Mere and Cambium,
  and library and binary targets for `graphshell/host` and Turnstone. Turnstone was checked again with `full-services`,
  `nomadnet`, `wasm` and `canvas-gpu`. Mere and Cambium gave no dead-code warnings. Rustc stays silent about unused
  *public* items, so those findings rest on the identifier index.
- Turnstone's engine features (`weld`, `scry`, `servo`, `lua`, `scripted-webgl`) were not built. An appendix item could
  be used only by one of them. Build those before removing anything near engines or shell input.
- Wasm, macOS and Linux builds and the other repos' optional features were not compiled. No tests were run.
- `cargo-machete` and `cargo-udeps` are not installed. Unused dependencies of individual crates were found by name only
  and are left out of this report. The workspace entries in G9 and M2 come from Cargo itself.
- No removal was tried. Each one needs a build of its consumers first.

## Sources

- Engine split D26, D39, D52: `mere/design_docs/`.
- Peripheral panes design: `peripheral_panes_architecture.md` in `graphshell/design_docs/`.
- Gloss outline: `graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_graph_view_curation_plan.md`, U6.
- Shim condition: `cambium/design_docs/cambium_docs/implementation_strategy/2026-12-14_split_closeout_plan.md`.

## Appendix: Turnstone items the compiler calls dead

Reported by rustc with default features and again with the service features on. Paths are under `src/`.

| Directory | Items |
| --- | --- |
| Top level | `cambium_pane.rs`: `new`, `resolve`; `cambium_pane.rs`: `grid_row_center_y`; `chrome_view.rs`: `NavBack`, `NavForward`, `NavigateRelationship`, `RevealRelationship` (variants); `custody_binding.rs`: `start`; `device_receipts_pane.rs`: `new`; `document_pump.rs`: `pump_documents`; `frozen_projection_pane.rs`: `new`; `identity.rs`: `root_subject`; `identity_inspection.rs`: `quads` (field); `inspector_view.rs`: `inspector_lines`; `inspector_view.rs`: `inspector_sections`; `recycle.rs`: `spawn_bin`; `retained_clip.rs`: `clip_sealer`; `roster_view.rs`: `roster_grid_rows`; `scenario.rs`: `0` (field); `session_graph_file.rs`: `load_snapshot`; `session_persistence.rs`: `0` (field); `settings_pane.rs`: `new`, `with_live_settings`, `settings`; `settings_pane.rs`: `shellbar_edge`; `surface.rs`: `focus_for_press`; `trail_memory.rs`: `TrailInferenceOwner`; `trail_memory.rs`: `InferenceSnapshot`, `InferenceSource`, `Flush` (variants); `trail_pane.rs`: `new`, `resolve`; `transcript_pane.rs`: `resolve` |
| `arrange_pane/` | `arrange_pane_new.rs`: `sync`; `compose.rs`: `live_toggle` |
| `chrome_view/` | `chrome_surfaces_selector_point.rs`: `layout_rebuilds`; `titlebar_height.rs`: `titlebar_height` |
| `denizen/` | `denizen_facets.rs`: `is_denizen`; `denizen_facets.rs`: `read_denizen_binding`; `issue_install_certificates.rs`: `issue_install_certificates`; `save_certs.rs`: `save_certs` |
| `inspector_pane/` | `inspector_pane_admission.rs`: `new` |
| `knot_authoring/` | `normalized_absolute.rs`: `normalized_absolute`; `place_held_address.rs`: `place_held_address`; `place_held_rewrite.rs`: `place_held_rewrite`; `vault_relative.rs`: `vault_relative` |
| `outer_frame/` | `outer_frame_native_source_node.rs`: `dom_ref`; `outer_frame_set_main_view_switch.rs`: `stamp` |
| `panes/` | `mod.rs`: `split_axis`, `new_is_first` |
| `resident_graph/` | `actions.rs`: `close`; `source.rs`: `source` |
| `session/` | `load_node_facets.rs`: `load_node_facets`; `load_session_graph.rs`: `load_session_graph`; `remove_place_binding.rs`: `remove_place_binding`; `save_node_facets.rs`: `save_node_facets`; `try_load_session_graph.rs`: `try_load_session_graph` |
| `settings_pane/` | `arrangement.rs`: `0` (field); `arrangement.rs`: `application_sources`; `commands.rs`: `apply_value`; `composition.rs`: `SETTING_KIND`; `composition.rs`: `component_key`; `composition.rs`: `composition_error`; `composition.rs`: `default_model`; `composition.rs`: `pane_setting_row`; `composition.rs`: `retained_rows`; `composition.rs`: `settings_rows_for_specs`; `composition.rs`: `SettingsCompositionValidator` |
| `settings_provider/` | `binding.rs`: `request_id`; `binding.rs`: `baseline_guard`, `setting_id`, `reference`, `is_disposed` |
| `shell/` | `controller_input.rs`: `session_pointer_button`; `foreign_a11y.rs`: `foreign_placements`; `foreign_a11y.rs`: `foreign_a11y_placements_in`; `hosted.rs`: `has_live_content`, `has_independent_reader_appearance`; `keys/shell_cambium_key.rs`: `on_key`; `outer_workspace/frame_body_rects.rs`: `frame_body_rects`; `routing.rs`: `is_graph_contribution_route`; `shell_publish_engine_inventory.rs`: `all_content_plans`; `shell_surface_plan.rs`: `pane_label`; `standard_content_engines.rs`: `standard_content_engines` |
| `swatch_pane/` | `neighborhood/extraction.rs`: `for_html_options`; `neighborhood/extraction.rs`: `First`, `Targeted` (variants); `swatch_pane_new.rs`: `new`, `resolve` |
| `trail_memory/` | `capture_core.rs`: `capture_source_document_in`; `capture_core.rs`: `verify_source_document`; `saved_sources.rs`: `load`; `saved_sources.rs`: `resolve`; `sealed_record_receipts.rs`: `inventory`; `sealed_record_receipts.rs`: `orphan`; `sealed_records.rs`: `load_definition`; `spawn_trail.rs`: `spawn_trail`; `spawn_trail_for_session.rs`: `spawn_trail_for_session`; `spawn_trail_with_capture_library.rs`: `spawn_trail_with_capture_library` |
| `ui/` | `chrome_has_content.rs`: `chrome_has_content`; `chrome_row_width.rs`: `chrome_row_width`; `hit_test.rs`: `hit_test`; `hit_test_scrolled.rs`: `hit_test_scrolled`; `ime_cursor_area.rs`: `ime_cursor_area`; `livery_paint_list.rs`: `livery_paint_list`; `node_rect.rs`: `node_rect`; `recompute_suggestions.rs`: `recompute_suggestions`; `retained_subtree_layout_selector_point.rs`: `rebuilds`, `scene`; `row_text_budget.rs`: `ROW_TEXT_BUDGET`; `scene_from_dom_scrolled.rs`: `scene_from_dom_scrolled`; `scene_from_dom_with_leaves.rs`: `scene_from_dom_with_leaves`; `subtree_node_rect.rs`: `subtree_node_rect` |
| `workbench_pane/` | `workbench_pane_new.rs`: `new` |
