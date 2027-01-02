# Turnstone architecture receipts

## 2026-12-29: native presentation and Inspector dispatch (Cambium D7, D10)

O-PC, Windows. With Turnstone 87c11315 the primary stopped at 40 frames with
the lens waiting and the primary batch outstanding. The Inspector stayed at
Ready after a press. With just the queue corrected the primary presented, but
the Save source point still reached the underlying Map. The queue and overlap
regressions each failed against the corresponding old behavior.

On eb0c3379 with both changes, `cargo test -p turnstone --lib` passed 2,077,
20 ignored. The mounted row and button resolved to the same bound action.
The surface test covered overlay and docked positions in both windows.
`cargo check -p turnstone --all-targets` and both Clippy hook commands passed
with warnings. Manifests unchanged.

The native debug executable with SHA-256
`54fdbe3872c29ff86fd3319ed41403e1ce5ed0c9beb04e8e2b3be7d216d09b26`
ran serially after ten minutes of desktop idle per launch. The no-wallet test
host refused the private save, leaving zero saved captures. For positive
checks Graphshell's `private_workshop_fixture` provided a disposable synthetic
payload epoch. Both the row and an independent named-button run saved A by
pointer, keyboard, command and a queued action delivered while B had focus.
Two stale requests failed. Explicitly saving the replacement produced the
fifth stored capture with a different source hash.

Local evidence: `Code/testing/turnstone/2026-12-29-d10/` (original coverage
in `before.json`, controls, build and test logs, and per-capture verification
in `recovered.json`). Under `Code/testing/cambium/2026-12-28-cf/` the
`retry-zzzzd10-*` directories retain failures and pictures. The selected
runs are `fixed`, `zverified` and `zzprimary`; `zbutton` is the independent
button run. The survey totals and other failures are in Cambium's
`design_docs/archive_docs/receipts/2026-12-22_conformance_plan_receipts.md`.

### 2026-12-29: four remaining scenario failures

On O-PC the same native build reproduced the old expectations and passed
both corrected scripts without survey instrumentation. At 390 logical pixels
the lens had no divider and the stored split stayed at 0.50. At 1,040 the
accessibility increment moved it to 0.51. Closing Settings repaired focus in
the lens. Creating a second primary pane exposed the Map tab for the focus
and Escape checks without a rail-coordinate click.

The source run matched the provider prompt and Visited X for `/X`, and only
the prompt for `orchid-only`. The seven capture records still showed four
saves, two stale refusals and an explicit replacement save. A separate
instrumented run paired all 12 native checks with nonblank captures. It
reported 1,314 accessibility findings and zero other failures. This is a
two-script rerun, not a replacement for the earlier survey.

Evidence: `Code/testing/turnstone/2026-12-29-d10-assertions/`, including
`verify-old`, `verify-narrow`, `verify-absent`, `verify-plain` and `verify-lint`.

### 2026-12-29: primary observations and activity menu routes

On O-PC at Turnstone `58bd673b`, temporary full-report instrumentation
reproduced all 1,314 findings at the same 12 primary captures: 18 in
`frame_lens_accessibility` and 1,296 in `r1_source_keep_seed`. All were
`MissingEnvelope` on host nodes with no advertised action. Lint used the
action map where it needed the producer's observation envelopes. The same
omission left passive nodes without metadata in `record-uxtree`.

At `6d7e663f`, the same roles and counts recurred. The activity rail added
63 `UnroutedAction(ShowContextMenu)` reports (8 and 55). They were false
positives too: the handler opened the placement menu, while lint's separate
action list omitted it. A normal control still refuses that action.

The ordinary native debug binary, SHA-256
`475ef0cc1a56b38c9f73f5f76085875b42c254c32ad56937fc45cd025f34cfc1`,
passed both unchanged scripts, then passed all 12 paired native lint checks
with zero findings. The saved trees contained 1,765 observations. Every
flagged ID on the integrated revision retained its role and advertised
actions. Both lens pictures were separate from the primary checks. The
source records contained four saves, two stale refusals and an explicit
replacement. Runs used disposable profiles, loopback fixtures and a synthetic
test custodian after ten minutes of desktop idle per launch.

`cargo test -p turnstone --lib`: 2,093 passed, 20 ignored. Controls caught
a removed envelope, an unrouted click, a colliding guest ID, an unsupported
menu and a stale generation. `cargo test -p graphshell-mcp --test server`:
16 passed, including snapshot redaction and tool compatibility. Both Clippy
commands passed with warnings. Manifests unchanged.

Evidence: `Code/testing/turnstone/2026-12-29-d10-lint/`, including `diag`,
`integrated`, `verify-plain`, `verify-lint` and `verify-comparison.json`.
The earlier survey and separate Workshop receipts stand as recorded.

## 2026-12-29: complete D7 shell and separate Workshop

O-PC, inventory at 6df1da04, before the fixes. The debug diagnostic build
recorded each finding's address, role, action kinds and admission class
without copying node text. It used the normal native lint step and
presentation guard. The output is local, not a second checker.

| Source | Reports | Diagnosis |
| --- | ---: | --- |
| Embedded documents and contributed panes | 804 | The observer indexed only the host. Of these nodes, 570 had no action admission, 163 had document routes and 71 had contributed routes. Use the producer's revision, tree ID and local ID. |
| Page zoom | 15 | Lint missed the existing leaf handler for three actions at five captures. Increment, decrement and setting a value reach the dial. |
| Contributed window roots | 7 | Missing geometry on two Nodes viewer and five dial captures. Publish the local pane bounds once. |
| Filter-list page | 9 | The survey substitute repeated one unlabeled image. The shipped local site provides labels and real resources. Keep the original negative control. |

That is 835 reports on 63 checks in 19 scripts, not 835 independent defects.
The first pass covered 371 shell captures and two standalone checks. Its
224 separate scenario failures across 45 scripts were not lint reports.
Workshop CF8 independently reported 61, 65 and 65 faults. Cambium 8b5c501e
corrected the focus colours, field edges, language and semantics of the two
previews. See its conformance plan receipt for the breakdown.

Regression controls: the missing window bounds test failed before the
fix. A child deliberately missing bounds still fails. Measured bounds,
overlapping guest IDs, protected text and stale or unsupported actions
remain covered. The Sky scripts need the Sky feature. An unoptimized
astronomy calculation tripped the ten-second presentation deadline before
their first capture. Optimizing only `sofars` in the dev build let both
scripts present, without moving the deadline or changing the calculation.
Knot used the writable temporary copies and file origin of its own runner.
The integration test for the token inventory includes the three reading-tab
tokens introduced by bb83a3d9 and still rejects duplicate names.

### Integrated checks

Turnstone on bb83a3d9 plus these changes, Cambium 8b5c501e, native debug
builds with `--features sky,authoring`. Each script counts once. The
first 11 completed scripts supplied 65 checks (binary SHA-256
`ae0513338bb0d5f90d069b12954f2d859bd59ee226258ffdb883faeec0f24c1e`).
The build with the Sky optimization supplied the other 308 checks across
80 scripts, including both Sky retries and the local Knot file, plus CF8
(SHA-256 `44b34fa47dfbcb79af35441b427835b63829c85ff069a5429dc6def0bc511b56`).
The two attempts stopped by the presentation guard do not count. Each
launch used a disposable profile after ten minutes of desktop idle. The
source workflow used the synthetic test custodian. Network fixtures were
local. The earlier failed receipts remain intact.

| Host | Verified | Accessibility findings | Other failures |
| --- | ---: | ---: | ---: |
| Shell | 371 capture pairs + 2 standalone | 0 | 183 across 42 scripts |
| Workshop CF8 | 3 captures, 263 / 272 / 270 nodes | 0, none waived | 0 |

The script hashes, ordered capture names, lint markers, adjacent capture
receipts and nonblank presentations were checked separately from process
status. These results describe the trees that were presented. They do
not certify every requested application state. The 183 other failures
include 164 assertions, among them theme selection and historical Sky
digests, and 19 other step failures, including two frame action targets.

Final `cargo test -p turnstone --lib`: 2,103 passed, 20 ignored; with
`--features sky,authoring`: 2,177 passed, 30 ignored. Earlier runs hit an
intermittent two-device clip timeout; the isolated retry and both final
suites passed. `cargo test -p graphshell-mcp --test server`: 16 passed.
Clippy with the two features passed with warnings. Dependency declarations
unchanged. Local evidence: `Code/testing/turnstone/2026-12-29-shell-workshop/`
on O-PC. Compare `audit-before.json` and `audit-verified.json`; the latter
uses `audit.py after verified` and points to each selected receipt. The
three Workshop screenshots are in `verified/workshop/`.

2026-12-30 integration: the convergence hook found two split sources in
the local lock. After the headed runs, `cargo update --offline -p mere-edit
-p mere-shex` aligned them with their already resolved siblings (Eidetic
b1706ba3 and Mere 8b6e5519). The Shex source tree was identical. The edit
crate added APIs. The native feature suite passed again with that lock
(2,177 passed, 30 ignored; `converged-suite.log`).

## 2026-12-30: D7 scenario behavior

Replayed the 42 scripts with non-lint failures after the December 29
survey. One primary cause per original message, including cascades:

- 96 stale assertions or driver actions. Use the current view intent
  for folds, physical coordinates for gestures and the displayed controls
  for viewer choice, rail focus and refusal messages.
- 64 missing or wrong inputs. Serve the pages, typed records and network
  services locally. Exercise the real engine-pack installer and synthetic
  test custody. Run the mixed Servo case on macOS, not a Windows fallback.
- 23 symptoms of product faults. Refresh a clean choice binding when
  Workshop adds a theme, preserve writer exclusion through trash moves,
  publish frozen lists and actionable section rows, and resolve singleton
  drag handles in the same coordinates as the hit test. In the rerun,
  give each Reader document root its own local viewport if unmeasured.

O-PC: 41 scripts, 183 nonblank captures with paired lint markers, zero
findings. The separate Workshop reports cover three captures with zero
faults and zero waivers. Two distinct visits and two authored frame
memberships survived the trail save. The Reader views shared one source
at widths 629 and 409, scrolled independently to 80 and 120, and the
survivor retained its identity and position. Default library tests:
2,121 passed, 20 ignored. With `sky,authoring,audio`: 2,206 passed, 30
ignored. Feature Clippy passed with warnings. Manifest pins unchanged.

iMac-M4: the authored Servo script passed with four nonblank captures.
A separate instrumented run, after adding host observations for mounted
producer lifetimes, reported 17 missing bounds at each of four captures.
They are the same Servo graft, nine descendants of hidden content and
seven text runs per frame. Servo 0.9 does not supply text-run boxes.
Keep the diagnostic visible; do not substitute parent geometry for text.

O-PC evidence: `Code/testing/turnstone/2026-12-30-scenarios/`, in
`classification.json`, `diag4/`, `diag5/`, `authored-final/` and
`mac-integrated/`. iMac-M4 has the native captures and tree probes under
the same relative evidence root. Original failures are preserved.

## 2026-12-30: Servo text geometry

Native Metal, iMac-M4. `cue_ui_mixed.scn` repeated the same 17 reports
at Inspector, primary, mixed retained and mixed native. Count each
producer-local node once, not once per capture. The graft and guest
have separate node number spaces.

| Nodes in the baseline | Classification | Correction |
| --- | --- | --- |
| Graft 1 | False positive | Check the mounted guest, not a transparent join. |
| Guest 3–11 | False positives | Guest 1 hides these descendants. Carry visibility on the structural walk. |
| Guest 17, 27, 28, 32, 33, 34 | Missing geometry | Use the document-space union of the run's own line fragments. |
| Guest 19 | Spurious exposed text | Line layout discarded a collapsed newline. Hide that run, not preserved spaces. |

With the old checker, adding the six rectangles took 17 reports to 11.
A temporary snapshot field confirmed hidden ancestry. Removing collapsed
whitespace took 11 to 10 on the additional wrapping fixture. Cambium
`177190bf` corrected those ten checker reports. Its planted guest still
fails when visible text or a control loses bounds. The Servo dependency
remains 0.9.0; three source files differ from the published crate.

The authored run passed unchanged. The same binary passed all four
paired native lint probes at their captures with six nonempty text boxes
distinct from their parent boxes. All four pictures were nonblank and
reviewed. An additional nested text run at (74, 314) grew from 88 to 160
CSS pixels tall on narrowing and returned to 88 on restoring the width.
Three preserved spaces kept a positive width and moved with that run.
These are native tree and presentation checks, not a VoiceOver walk.

On the same macOS checkout, `cargo test -p turnstone --features servo
--lib -- a11y accessibility` passed 71 tests, including the planted
missing-bound scenario and the redaction and producer-lifetime controls.
Cambium's [checker receipt](https://github.com/merely-made/cambium/blob/177190bf617229b634443eb1f1689185414008b9/design_docs/archive_docs/receipts/2026-12-22_conformance_plan_receipts.md#2026-12-30-d7-native-lint-visibility)
records the shared tests.

Local evidence: `Code/testing/turnstone/2026-12-30-servo-bounds/`.
iMac-M4 has `before/`, `producer/`, `whitespace/`, `authored-after/`,
`after/` and `wrapped-after/`, with the two verification scripts. O-PC
has the source comparison, checker tests and screenshot previews.
