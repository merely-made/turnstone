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
