# Turnstone and Graphshell synthesis: checks

## 2026-12-19. Viewer delivery calibration

[Delivery review](../../2026-12-01_graphshell_synthesis_plan.md#delivery-budgets-d54), Turnstone `cdc09b11`, Windows, read-only WebGL2 viewer. This is the repository fixture on loopback, not the public site or editable application.

**Build.** From `ports/graphshell/web`, `python scripts/build-viewer.py --offline --target-dir <turnstone-target> --out-dir <out> --terser <terser>` with rustc 1.100.0, wasm-bindgen 0.2.129 and Terser 5.51.2. The default viewer profile and engine-free worker passed every file check. The main Wasm was 3,597,249 B gzip6 and 3,580,418 B gzip9 against 3,670,016 B. The physics Wasm was 492,831 B gzip6. All seven `test_viewer_budget.py` cases passed, including rejection of oversized assets.

**Delivery.** Headless Chrome 159.0.8154.112, SwiftShader, 1280 × 900 at scale 1. Serve `viewer.html` with the import of `viewer.js` deferred to activation and presentation diagnostics enabled. Assert that earlier requests exclude viewer assets. Node precompresses bodies with gzip level 6 or Brotli quality 9. Pace each response at the stated decimal rate with a 50 ms delay per request. Allow one hour of cache reuse; the loader requests the dataset afresh. Cold runs clear the HTTP cache within the same browser process. Measure activation to the first `data-presentation-sequence` and first physics worker reply. A presentation stamp does not measure a completed input, display scan-out or field Web Vitals.

| Site presenter dataset | Mbit/s | Runs | First presentation (ms) | First worker reply (ms) | Critical body bytes | All activation body bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold gzip | 5 | 1 | 6,500 | 7,494 | 3,644,416 | 4,141,926 |
| Cold gzip | 10 | 3, median | 3,544 | 4,137 | 3,644,416 | 4,141,926 |
| Cold gzip | 25 | 1 | 1,809 | 2,293 | 3,644,416 | 4,141,926 |
| Warm gzip | 10 | 1 | 242 | 287 | 5,300 | 5,300 |
| Cold Brotli | 10 | 3, median | 2,889 | 3,435 | 3,029,129 | 3,481,260 |
| Warm Brotli | 10 | 1 | 287 | 326 | 4,677 | 4,677 |

Count both loaders, data, module glue and Wasm as critical. The three worker assets make eight cold requests in all. The initial HTML, headers and transport framing are excluded. Node's gzip output differs from Python's gate bytes. The history fixture instead of the presenter dataset took 4,143,113 B total in one cold 10 Mbit/s gzip run. Keep separate measurements for real histories and changing data.

At 10 Mbit/s the slowest of three cold gzip presentations took 3,594 ms. Critical bodies alone account for 2,916 ms, leaving about 680 ms for the rest of that path. Three cold Brotli presentations ranged from 2,889 to 3,060 ms. Brotli saved 660,666 B per cold activation (0.66 GB per 1,000). A server cache can reduce origin traffic independently. With a 15,000,000-byte Chrome disk cache, the repeat request also fetched the main Wasm: 3,628,318 B and 3,175 ms. Repeating the pair with normal cache settings transferred only 5,300 B on the return and presented in 209 ms. Do not assume every return is warm.

Local files under `Code/testing/turnstone/delivery-20261219/before/`: `viewer-delivery.json`, `compare.cjs`, `timings-comparison.json`, small-cache `timings.json` and normal-cache `timings-normal.json`. The sample sizes support comparing paths, not estimating population percentiles.

**Optional size pass.** Repeated the same 11 opens with `--wasm-opt` (Binaryen 132, `-Oz --converge`, identical viewer source; report stamped `7d813a63`). All file caps passed. Across the eight cold requests, gzip fell by 2,631 B to 4,139,295 B and Brotli grew by 9,105 B to 3,490,365 B. At 10 Mbit/s the median first presentations were 3,566 ms and 2,880 ms respectively. This pass barely changed delivery compared with the choice of HTTP encoding. The parent directory holds `viewer-delivery.json`, `timing.cjs` and `timings.json` for that comparison.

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
