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
