# Turnstone and Graphshell synthesis: checks

## 2026-12-18. Baseline before the portable application merge

Source: Turnstone `1f73bfa4`, Windows. The [plan](../../2026-12-01_graphshell_synthesis_plan.md) defines the intended behavior. These observations do not qualify the merged app.

- From the repository root, `cargo check --offline --target wasm32-unknown-unknown -p turnstone --lib` fails. `mio` rejects this Wasm target. The inverse dependency tree reaches it through Tokio. From `ports/graphshell/web/`, `cargo build --offline --target wasm32-unknown-unknown -p graphshell-web` succeeds in the development profile. Both dependency trees include Pelt, Genet, Cambium and wgpu. Graphshell resolved at `d764d4cf` in the root and `9dea3abc` in the web workspace. Neither tree establishes release size or performance.
- Headless Chrome, WebGL2, saved-graph route. The old Enter step did not open details. Temporary scenario copies used Panes → Document tools → Open details. Edit and cold reopen in the same browser profile passed with the saved title and both tags. The original failure and rerun are under `Code/testing/turnstone/web-feasibility-20261218/{1,2}/`. The exercised workspace was the imported port; the browser run did not mount Turnstone's App.
- Measured tracked Rust files under the two source directories, including tests. Count physical lines per file, including blanks and comments. `house line-ceiling` passed on both sets with the declared exceptions.

| Source | Files | Lines | Median | At most 30 lines | Over 600 | Largest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `src/` | 1,795 | 282,534 | 74 | 625 | 0 | 600 |
| `ports/graphshell/src/` | 204 | 87,211 | 292 | 4 | 34 | 3,767 |

- `cargo fmt --check -p <package> -- --files-with-diff` returned differences for `turnstone` (254 paths), `graphshell` (37) and `graphshell-web` (36, from the web workspace). The union was 327 distinct Rust paths. These are package counts, not counts restricted to the two directories above. No reformat was performed.
