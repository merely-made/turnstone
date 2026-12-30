# Arrangement history

## 2026-12-30 · X-PC

The first Turnstone library run on 130266b with D127 changes passed 236
tests covering named placements, scope, activity, reading, bindings, live
views, chrome, accessibility, actions and surface traversal. A later run
passed 134 and failed one: the test unloaded the catalog to exercise
personal history and then tried to write a new arrangement without loading
that catalog. The stale write was refused. Split the two tests, keeping
both assertions.

Native build: cargo build -p turnstone --bin turnstone. Browser check:
cargo check --target wasm32-unknown-unknown --lib in ports/graphshell/web.
The browser check exercises compilation, not interactive browser input.

Private X11 with xfwm4, lavapipe and disposable profiles. The first run
confirmed the pointer and Alt+Left/Right round trip with Arrange focused
but exposed an incidental Map bookmark and a fresh C inheriting B's
history. The second used live local notes and an existing X to B trail.
Opening the named split retained Read. Alt+Left returned A, Alt+Right
returned B and C. The first timed captures trailed input, so the check
used window titles and settled frames. Enter on Previous page in this tab
in Panes showed X beside C. The single Forward arrow returned B. Doubled
Back showed A alone, doubled Forward restored the two reading stacks.
Focusing the second showed C. The saved personal record showed A and B as
the two scope visits, X to B at B, and C alone in its own history.

Local logs and images: X-PC, Code/testing/turnstone/2026-12-30-arrangement-history.

A fresh process opened a copy of the second profile that omitted the
arrangement catalog. At 1024 by 600 the two reading stacks appeared as
tabs. Alt+Left showed A and Alt+Right brought back B and C. Widening the
window to 1400 by 876 revealed both columns again.

The revised focused Turnstone library run passed 137 tests, including
the separate cold, branching, peer focus, live attachment and refusal
cases. The earlier and revised runs overlap.

The final Turnstone test binary passed 239 tests (22 named arrangement
tests), including the focused cases and the chrome and accessibility
suites. Graphshell passed 38 workspace model tests with
`cargo test -p graphshell --lib --no-default-features --features workspace-editor -- forme_workspace:: --test-threads=1`.
The browser was not driven interactively.
