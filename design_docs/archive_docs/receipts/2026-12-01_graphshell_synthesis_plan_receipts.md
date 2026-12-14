# Graphshell synthesis: receipts

Plan: `design_docs/2026-12-01_graphshell_synthesis_plan.md`.

## 2026-12-10: first headed pass on `synthesis-merge`

Base `e9d3fbf2` plus the changes committed with this file, `graphshell`
`04be94cb` (`synthesis-lifts`), `mere` `ee10ada8a` (`synthesis-drawer`),
patched in through an untracked cargo config. `rustc 1.99.1`,
`x86_64-pc-windows-msvc`, dev profile, isolated target directory, lock copied
from `main` `4c26b75f`.

| Command | Result |
| --- | --- |
| `cargo test --lib` | 1801 passed, 0 failed, 17 ignored |
| `cargo build --bin turnstone` | built |
| `cargo test -p cambium --lib surface` (graphshell `host`) | 16 passed |

Headed runs, each on its own fresh `TURNSTONE_ROOT` under
`Code/testing/turnstone/synthesis/<name>/root`, captures beside it, 2x display.
The result is the first line of `captures/scenario.done`.

| Scenario | Result | Frames | Captures |
| --- | --- | --- | --- |
| `browser_chords` | ok | 172 | 2 |
| `rung5_trail` | ok | 148 | 2 |
| `rung5_panes` | ok | 103 | 4 |
| `command_packs_cp4` | ok | 158 | 4 |
| `mod_projects_mp5` | ok | 202 | 7 |
| `mod_projects_mp6` | ok | 219 | 9 |
| `document_a11y_micron` | ok, after a selector fix in the script | 145 | 2 |
| `rung6_session_labels` | ok, after the lease fix | 190 | 4 |
| `overmap_o3` | ok, after the lease fix | 252 | 3 |
| `drawer_dock` | ok | 185 | 5 |
| smolweb acceptance, `titan-mutation` | ok | | |
| smolweb acceptance, `spartan-mutation` | fail | | |
| `rung5_gloss_composite` | fail | 603 | 6 |
| `rung6_delete_recover` | fail | 280 | 5 |
| `rung7_lens_ops` | fail | 48 | 0 |
| `rung7_lens_session_switch` | fail | 259 | 0 |
| `rung7_tearout` | fail | 56 | 0 |
| `smolweb_input` | fail | 237 | 2 |

Not run: `place_two_windows` and the four Place scripts (need a `peers` build),
the weld scripts (need `--features weld` and CEF).

`drawer_dock`, window sizes in logical pixels:

```text
resize 1100 700; act Open Inspector pane   drawer docked, 320 wide
drag the divider 120 physical px left      drawer 380 wide;
                                           root/application/settings.json: "drawer_width": 380
resize 800 600                             drawer hidden
act Open Inspector pane                    overlay over the Stage's right side
click role:button Close Drawer             overlay gone; capture digest equals the hidden frame's
```

Faults the pass found and this branch fixed:

- Overview's composed sections column did not take the wheel
  (`inspection_scroll_root` looked for the old root).
- A missing or empty scenario file ended `RESULT ok` with no steps; it now
  fails and names the file.
- Deleting a session failed while the closing session's writer lease held the
  directory; `apply_trash` releases the lease first.
- The overlay Drawer's close row had no style and drew as dark text on the
  dark panel.

Failures left, with what was found:

- `spartan-mutation`: Inker gives the `text/gemini` MIME type precedence over
  the `spartan` scheme (`document-lanes/src/smolweb.rs`), so the `=:` submit
  line draws as plain text and no input opens. Not a Turnstone fault.
- `rung5_gloss_composite`, `rung6_delete_recover`: every step passes but
  `assert focused 'example'`. Graphshell's `recover_node` (`canvas/input.rs`)
  does not select on the mint path. Present on `main`.
- `rung7_*`: "no successful window presentation for ten seconds"; the second
  window never presents on this machine, and a control script with no branch
  code in its path fails the same way.
- `smolweb_input`: needs live network content that is no longer served.

## 2026-12-10: Map labels, and checks on the three branches

| Command | Result |
| --- | --- |
| Turnstone `cargo test --lib` | 1803 passed, 0 failed, 17 ignored |
| Turnstone `cargo clippy --workspace --all-targets` (run before the Map label change) | exit 0, warnings only |
| Graphshell `cargo test -p mere-cartography --lib --features canvas,physics-engine` | 773 passed, 0 failed, 17 ignored |
| Graphshell `cargo test -p graphshell-host -p cambium -p mere-view -p incipit-session --no-fail-fast` | all targets pass but `incipit-session --test codicil`: 6 passed, 2 failed |
| `responsa check` | manifest is current |

The two `codicil` failures (`legacy_v1_codicil_loads_and_imports_its_inline_metadata`,
`codicil_profiles_are_explicit_and_legacy_inputs_require_qualified_replay`) end in "is in an old
form this build does not read (a bare snapshot, codicil version 1)". The branch's only change in
that crate is `src/access.rs` and `tests/access_visited_address.rs`. Not run on `main` for
comparison. The first run of this command failed to compile `graphshell-host` (`sign_derived` not
found) because the worktree's untracked `host/Cargo.lock` was older than `main`'s; it was replaced
with `main`'s copy.

Headed, `map_labels` on a fresh `TURNSTONE_ROOT`: `RESULT ok`, 131 frames, 3 captures. The start
frame shows twelve nodes each with a label under it; after three offline visits and closing their
tiles, fifteen nodes, the three in view labelled.

## Places rows in scenarios, and the codicil failures traced (2026-12-10)

- `cargo test --lib -- places observe scenario` (same env and `--config` as above): 85 passed, 0 failed, among them `places_pane::tests::the_snapshot_carries_the_rows_while_the_pane_is_open`.
- `cargo clippy --workspace --all-targets` after Map labels and the snapshot change: exit 0, warnings only.
- `incipit-session --test codicil`, 2 failed: `git diff main HEAD -- host/crates/incipit/session/tests/codicil.rs` is empty; the refusal text (`a bare snapshot, codicil version 1`) is `pandect::graph_codicil_hook::BARE_SNAPSHOT`, added on Mere `main` by `6eb86c16f`. The Graphshell worktree builds against Mere `main` through its lock, so `main` has the same two failures with a current lock.

## D52 to D55 (2026-12-12)

- `cargo test --lib` (same env and `--config`): 1835 passed, 1 failed (`ordinary_smolweb_input_navigates_and_refetches_with_a_percent_encoded_query`, which asserted the old tile anchor for a page with no tile); after that test moved to `member_ask_anchor`, `cargo test --lib -- recall_never_outranks sensitive_smolweb local_micron ask`: 113 passed, 0 failed.
- `cargo clippy --workspace --all-targets`: exit 0. `cargo clippy -p mere-view --all-targets --features front-canvas`: exit 0. `cargo test -p pandect` in the Mere worktree: 103 passed.
- Headed, scratch profiles, `lane17\run-scn.ps1`: `drawer_dock` RESULT ok, 7 captures (06 shows the overlay reopened by the bar's button after the selector fix, 07 closed); `overview_drawer` RESULT ok, 4 captures; `overmap_o3` RESULT ok, 3 captures.
- `browser_chords` and `map_labels`: the app exits with `panicked at accesskit_consumer-0.39.3\src\text.rs:732:45: called Option::unwrap() on a None value`, right after `content session live ... engine=graphshell.internal` for the first tile a typed address opens. Stack: `accesskit_windows::node::NodeWrapper::name` -> `NodeRef::write_value` -> `Range::write_text`, under `Adapter::update_if_active` from `cambium_winit_a11y::forest_publisher::submit_native`, so it only runs while a UI Automation client is attached. Checked against the past: `git checkout --detach c17a06af` (the commit `map_labels` passed on 2026-12-10), same build command, `map_labels` panics the same way today. Not from D52 to D55.

## Merge with main (2026-12-12)

- Conflicts, Turnstone (`git merge origin/main`, `1281caad`): `src/ui.rs`, `src/ui/chrome_sheet.rs`, `src/ui/cambium_sheet.rs`, and the field-preview test case file. Graphshell (`git merge a0996a7d`): `cambium/CHANGELOG.md`, `cambium/src/shell.css`, cartography `canvas/build.rs` and `canvas/frame/render_loop.rs`.
- A first merge of Graphshell `origin/main` (`09038cb6`) failed the Turnstone build with `multiple different versions of crate mere_surface_api` in `knot-document`, `redshank-surfaces` and `distillery` (0.2.0 from the lock, 0.3.0 from the worktree). Redone against `a0996a7d`; the cartography files resolved the same way both times.
- Graphshell at the merged tree (target `C:\t\cargo-targets\graphshell-synthesis`): `cargo test -p mere-cartography --features canvas,physics-engine` exit 0 (767 passed, 0 failed, 17 ignored on the first pass); `cargo test -p cambium -p control-tokens -p mere-view` exit 0; `cargo clippy -p mere-cartography --all-targets --features canvas,physics-engine` exit 0; `cargo clippy -p graphshell-host -p cambium -p control-tokens -p mere-view -p incipit-session --all-targets` exit 0.
- Turnstone at the merged tree, with `control-tokens` added to the `--config` patch: `cargo test --lib` 1837 passed, 0 failed, 17 ignored; `cargo clippy --workspace --all-targets` exit 0; `cargo build --bin turnstone` exit 0.
- Headed, scratch profiles: `drawer_dock` RESULT ok (7 captures), `overview_drawer` RESULT ok (4), `overmap_o3` RESULT ok (3), `facet_fork` RESULT ok (1). `map_labels`: `map_labels_12_start.png` shows twelve nodes, each captioned under its body; the app then exits at the `accesskit_consumer` panic recorded above.
- Not rerun after the merge: `cargo test -p pandect` (Mere unchanged) and `incipit-session --test codicil` (two failures `main` has too).

## D56 to D59 (2026-12-13)

- Graphshell (`c561ec12`, Cambium's published search): `cargo test -p cambium` 499 passed, 0 failed; `cargo clippy -p cambium --all-targets` exit 0.
- Turnstone after D58 and D59 (`219372f6`): `cargo check --lib --tests` exit 0; `cargo test --lib -- resident_graph arrange_pane panes palette` 193 passed after three test fixes (a selector, a fixture's request counter, and a comparison that included the fixture's owner name).
- Turnstone after the pane side of D56 and D57: `cargo clippy --workspace --all-targets` exit 0; `cargo test --lib` 1885 passed, 0 failed, 17 ignored. `house line-ceiling` exit 0 on both trees.
- Not seen headed: no scenario opens a resident graph, so the Arrange `Kept` group, the `Kept links` tab and the kept copy tile are covered by lib tests only. The three `Shell` search wrappers and the spawn branch that builds the kept copy document have no test of their own.
- Headed smoke after `bf8163e5`, scratch profiles: `drawer_dock` RESULT ok (7 captures), `overview_drawer` RESULT ok (4).
- The machine held four to nine other cargo builds from 02:50 to 04:44 ET, over the cap of three; the first compile of this work ran at 04:44.

## D60 and the end of the Kept pages panel (2026-12-13)

- `cargo test --lib -- omnibar surface_search resident_graph palette a11y observe app_commit pane_search kept`: 223 passed, 0 failed, 4 ignored.
- One chained run, exit 0: `cargo clippy --workspace --all-targets`, `cargo test --lib`, `cargo build --bin turnstone`. The chain kept only the last command's output, so the full lib count is not recorded here; the run before it was 1885 passed.
- Headed smoke on that build, scratch profiles: `drawer_dock` RESULT ok (7 captures), `overview_drawer` RESULT ok (4).
- Not seen headed: the search lane, the kept copy tile, the `Kept` group in Arrange and the `Kept links` tab, since no scenario opens a resident graph. The shell's `effect_pane_search` and `resync_pane_search` have no test of their own; the app's half and `surface_search::*` do.

## Second merge with main (2026-12-13)

- Merged: Mere `origin/main` (`3def854ec`) with no conflict, as `238384e88`. Graphshell `origin/main` (`ad38bfa1`), three conflicts: `cambium/CHANGELOG.md`, `cambium/src/control_sheets/shell.rs`, `cambium/src/surface.rs`. Turnstone `origin/main` (`f50a8ea2`), fifteen: the plan, `decisions.toml` (regenerated with `responsa regen --stage`; `responsa check` says the manifest is current), `src/app/user_agent_decision_arms.rs`, `src/user_agent_decision.rs`, `src/chrome_view.rs`, `chrome_surfaces_sync.rs`, `window_chrome_view.rs`, the shared title bar test cases, `src/settings_pane/tests.rs`, `commands_tests.rs`, `src/settings_provider.rs`, its `tests.rs`, `src/shell/builtin_surfaces.rs`, `shell_new.rs`, `shell_publish_engine_inventory.rs`.
- Both untracked lock copies were refreshed from the main checkouts before building.
- Graphshell at the merged tree: `cargo test -p cambium -p control-tokens -p mere-view` exit 0 (`cambium` 508 passed, `control-tokens` 7, `mere-view` 41); `cargo test -p mere-cartography --features canvas,physics-engine` exit 0 (770 passed, 0 failed, 17 ignored); `cargo clippy -p cambium -p control-tokens -p mere-view -p mere-cartography -p graphshell-host -p incipit-session --all-targets` exit 0; `house line-ceiling` exit 0.
- Turnstone at the merged tree: `cargo check --lib --tests` exit 0; `cargo test --lib` 1913 passed, 0 failed, 17 ignored; `cargo clippy --workspace --all-targets` exit 0; `cargo build --bin turnstone` exit 0; `house line-ceiling` exit 0.
- The sign-in memory test `ambiguous_authentication_shows_authority_and_refuses_process_memory` is rewritten for Asks and passes in the lib run: the prompt names `server or proxy secure.example:443`, the toggle is refused, the band's button reads `Ask each time` and is disabled, and a draft forced to remember still sends `remember_for_process: false`.
- Mere at the merged tree (`238384e88`): `cargo test -p pandect` exit 0 (113 passed in the lib), after its untracked lock was refreshed from the main checkout; with the stale lock it failed to compile against an older `eidetic`.
- Headed on the merged app, scratch profiles: `drawer_dock` RESULT ok (7 captures), `overview_drawer` RESULT ok (4), `overmap_o3` RESULT ok (3), `facet_fork` RESULT ok (1). `07_overlay_closed_by_button.png` read by eye: bar with `Keep`, `Drawer`, `Panes`, twelve captioned nodes.
- Not rerun: `incipit-session --test codicil`, `map_labels` and `browser_chords` (the `accesskit_consumer` crash above). No scenario shows a sign-in Ask, so `Ask each time` is lib-tested only.

## `a5_floating_pane` on the branch (2026-12-13)

- The scenario's `click-at` points assume a 1x display. This display is 1.5x (a `resize 1024 600` window captures at 1536 x 900), so it was run as a scratch copy with `resize 1024 600` and every point multiplied by 1.5 (`lane\a5_15y.scn`).
- As written, the click meant for the floated Overview (`800 100`) lands about 7 px above its title bar, so Overview is not raised and `floats == roster,gloss` fails. Moved to `800 122` in the scenario. With that, float, raise and both dock steps pass (`01_gloss_float`, `02_gloss_raised`, `03_gloss_docked_nested` captured, no failed assert).
- The tear-out half stops at "no successful window presentation for ten seconds", the second-window fault this machine has for every `rung7_*` run. Not verified here: tear out, return, and the last dock.
- Not established: whether the 7 px came from the branch's bar or from `main`.

## Viewer budget gate (2026-12-13)

- `python -m unittest test_viewer_budget -v` in `ports/graphshell/web/scripts` on the merged branch (`ea7971dc`, Python 3.11.14): 7 tests, OK. The cap it pins is 3,670,016 bytes gzip.
- These tests check the gate, not the viewer. `build-viewer.py` was not run, so the branch's real viewer size is not measured.

## D61 to D64 (2026-12-13)

- Where it ran. O-PC had five to nine cargo builds from other sessions from 19:00 to past 22:30 ET, so the branch's queued runs did not start for hours. Mark allowed the fleet for testing. The three branches were pushed to test clones on iMac-M4 (`~/Code/worktrees/synthesis-test/{turnstone,graphshell,mere}`, cloned with `--shared` from that machine's main checkouts, which are untouched), the uncommitted work went over as a patch, and cargo ran through that machine's `build_storage.py` wrapper, lane `turnstone-synthesis`. The family patch table sits in `synthesis-test/.cargo/config.toml`, since the wrapper refuses `--config` files.
- O-PC, before the test fixes: `cargo check --lib --tests` exit 0 (20:46 ET).
- iMac-M4 (macOS 26.5.1, rustc 1.99.1), first full run: cold build 5 min 25 s; `cargo test --lib` 1923 passed, 14 failed, 14 ignored. The 14: ten older Ask tests that open an Ask on a node in no tile and expect it to hold the keys, which D64 ends; four `drawer_button_cases` tests whose window widths assumed the 108 px of caption buttons that macOS does not draw in the title row (`caption_width` is 0 there). One of the four, `the_buttons_name_follows_the_drawer_and_its_press_shows_or_hides_the_overlay`, predates this work, so it would fail on macOS on `main` as well; not checked there.
- After the ten tests were moved onto real tiles (`open_tile_in_front`, `open_side_by_side_tiles` in `ask_arms_tests.rs`, no assertion changed) and the widths made platform-aware: `cargo test --lib` 1937 passed, 0 failed, 14 ignored (17 are ignored on Windows).
- The defect D64 answers, shown: with `ask_anchor_drawn` made to return true for every tile (the old behaviour), `cargo test --lib -- hidden_tests` gives 2 passed, 6 failed; `a_permission_ask_on_a_background_tab_waits_without_the_keys` fails with `a hidden Ask holds the keys: Some(Tile(..))`. With the rule in place all 8 pass.
- `cargo clippy --workspace --all-targets` exit 0 on iMac-M4, run again at commit 3b402d3f (exit 0, no error lines). `house line-ceiling` exit 0 on O-PC.
- O-PC (Windows), commit 3b402d3f, once its build slots opened: `cargo test --lib` 1941 passed, 0 failed, 17 ignored (exit 0 at 22:46 ET); `cargo build --bin turnstone` exit 0 (22:48 ET).
- Headed on O-PC with that build (23:05 to 23:07 ET, each under its own `TURNSTONE_ROOT`): `drawer_dock` ok (7 captures), `overview_drawer` ok (4), `overmap_o3` ok (3), `facet_fork` ok.
- D62 seen in a window: scratch scenario `lane\regular_drawer.scn` (not in the repo) sizes the window to 800 x 600 logical px, a Regular bar. `click surface:chrome role:button Open Drawer` and `Close Drawer` both land. Capture `01_regular_bar_drawer_hidden` shows the bar reading Reload, node, Keep, Pages 12, Related 0, Drawer, Panes; `02_reopened_by_regular_bar_button` shows the Inspect overlay open and the button reading Close Drawer. The scenario's result line is fail, for a reason of its own: its later step `act Show downloads` names no command. That step was meant to show D63 and was not rerun.
- Not verified: the D64 waiting mark and a hidden Ask in a real window (no scenario makes a background tab ask for a permission); D63 in a window beyond `overview_drawer` passing; a restored kept copy in a window. The kept copy read has never met a resident: its pick, its address and its waiting list are unit-tested, the thread and the route are not. Clippy was not run on Windows for this commit.

## D65 to D68 (2026-12-13)

- Graphshell `synthesis-lifts` 836139ad (`cargo test -p mere-cartography --features canvas,physics-engine -- label`: 23 passed, O-PC). Mere `synthesis-drawer` a73555c29 (`cargo test -p pandect -- map_label`: 2 passed, O-PC). Both pushed to the iMac-M4 test clones before the Turnstone runs there.
- Turnstone, O-PC: `cargo test --lib` 1945 passed, 0 failed, 17 ignored (exit 0, 23:48 ET); `cargo build --bin turnstone` exit 0 (23:49 ET); `house line-ceiling` exit 0.
- Turnstone, iMac-M4: `cargo test --lib` 1941 passed, 0 failed, 14 ignored; `cargo clippy --workspace --all-targets` exit 0, no error lines.
- An earlier filtered run on O-PC failed one test, `settings_pane::tests::pane_renders_controls_from_setting_control_not_setting_ids`, which counts the Settings page's rows; the new toggle row makes 41 rows, 43 apply controls and 13 toggles, and the test now says so.
- One test failed once in a lane's filtered run and passed alone and in both full runs: `settings_provider::owner::tests::guarded_revision_diagnostics_carry_numeric_domain_and_revision_facts` (it reads a global tracing capture). Not from this work as far as seen; not chased.
- Headed on O-PC with the new build, each under its own `TURNSTONE_ROOT`, so each starts from the default layout and draws the Rail: `drawer_dock` ok (7 captures), `overview_drawer` ok (4), `overmap_o3` ok (3), `facet_fork` ok. Scratch `lane\regular_drawer.scn` ok with its last step corrected to `key ctrl+j`: capture `03_history_then_downloads_one_overview` shows the Rail on the left, the Regular bar with `Drawer`, and one Overview tab in the drawer after `Show history` and then `Ctrl+J` (D63 seen; the Downloads section itself is below the fold in that capture). Scratch `a5_15y` passes its float, raise and dock steps and dies at the second window as before.
- Seen in that capture and not acted on: four Rail entries (Roster, Overmap, Arrange, Places) draw a name with no glyph above it, and the Rail is wider than the 44 px the plan's UI section gives.
- The Rail default moves the Stage's left edge. Scenarios that click by point near the left edge and were not rerun: `browser_weld_direct_windows`, `settings_hidden_a11y`, `s1_pointer_drag_windows`, `rung6_session_labels`, `selected_text_drag_macos`; about thirty more use points further in (list in `lane\lane-27c-notes.md`).
- iMac-M4 co-op first step (lane notes `lane\lane-28-notes.md`): builds through `build_storage.py`, `turnstone` in lane `turnstone-synthesis` (cargo 1 min 11 s warm), `djinn --features passphrase-fd` in a new lane `graphshell-synthesis` (1 min 38 s), the two fixture examples (56 s). A probe run of `smolweb_pack_transport_blocked.scn` under `coop-probe/` returned RESULT ok with 270 frames and 2 non-blank captures, so a window presents from ssh. The baseline was not run (see the plan's Progress). An installed Djinn and custodian have been running on that Mac since 24 November; they are Mark's and were not touched.
- Not verified: the Settings row in a window; a Map with the switch off; a held visit reaching a facet in the running app (the actor, the update and the copy are tested together in `trail_memory` lib tests; the shell's update drain delivering it is not); the co-op baseline; kept pages against a resident.

## Onto the Cambium split (2026-12-14)

- Merged: Turnstone `98a4fd0e` into `synthesis-merge` (`6268e493`), Graphshell `4b759b56` into `synthesis-lifts` (`ffea2614`), Mere `3a42b868` into `synthesis-drawer` (`aae2af5b8`). Cambium `synthesis-toolkit` `77374023` on `42736a78` carries the thirteen toolkit files; the patch applied except a changelog hunk and a fixed token total Cambium had removed.
- First iMac-M4 lib run after the merge: 1950 passed, 1 failed, 14 ignored. `narrow_controls_fit_between_the_compass_and_captions_at_zoom` found the address 128 px wide at 420 px, 4 px under main's floor, taken by the branch's drag strips. Fixed by showing the strips only while no command is displaced.
- After the fix: O-PC `cargo test --lib` 1955 passed, 0 failed, 17 ignored; iMac-M4 1951 passed, 0 failed, 14 ignored; iMac-M4 `cargo clippy --workspace --all-targets` exit 0; O-PC `cargo build --bin turnstone` exit 0. Cambium `cargo test -p cambium --lib` on iMac-M4: 514 passed.
- Headed on O-PC, each under its own `TURNSTONE_ROOT`: `drawer_dock` ok (7 captures), `overview_drawer` ok (4), `overmap_o3` ok (3), `facet_fork` ok, scratch `regular_drawer` ok (3). Seen in `regular_drawer` capture 03: the bar is main's icon row (reload, keep, Drawer drawn pressed with the Inspect glyph, pages, related, peek, layout, Panes), with the Rail on the left and one Overview tab in the drawer. Scratch `a5_15y` floats, raises and docks, then fails at the second window as before.
- Crate tests on O-PC: `cargo test -p mere-cartography --features canvas,physics-engine -- label` 23 passed; `cargo test -p mere-view --features query` against the Cambium worktree 86 and 1 passed, after `presented.rs`'s test module gained its missing `QueryViewSpec` import (`synthesis-lifts`); `cargo test -p pandect -- map_label` 2 passed. Their iMac-M4 runs were started and not read: ssh to that machine began refusing the key at about 09:37 ET.
- Not verified: a wide bar's `Show history` button in a window; any pointer scenario near the bar's commands, which main's row moved.
