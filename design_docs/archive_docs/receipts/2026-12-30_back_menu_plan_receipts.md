# Back menu

## 2026-12-30 · X-PC

Based on 7a474a7. The first native Turnstone library suite passed 243 tests.
Coverage: named arrangements, scope navigation, activity, reading, bindings,
live views, chrome, accessibility, actions, menu routing and surface traversal.
The new focused tests also passed when invoked directly.

Built the desktop application with cargo build -p turnstone --bin turnstone.
Ran the workspace-editor forme_workspace tests in graphshell: 38 passed.
Checked the product browser adapter with cargo check --lib --target
wasm32-unknown-unknown from ports/graphshell/web. This checks compilation,
not browser input or rendering.

Private Xvfb, xfwm4, D-Bus, lavapipe and XTest with a disposable profile.
Opened B and C from A with Arrange focused. Right-click Back listed
« A. Current document · Previous layout before ‹ X. Earlier page.
Escape dismissed it. Holding the primary button opened the same menu
before release. Release left the menu and both documents in place.
Down and Enter selected X beside C. Forward returned B. Clicking the
layout row restored A; Forward restored B beside C. Moving away and back
cancelled a held press. A short click returned A. Reopened with Forward
and selected X by pointer, then checked that Escape before releasing a
hold still left B beside C. Checked settled frames and window titles.

Local evidence: Code/testing/turnstone/2026-12-30-back-menu on X-PC,
including head1. Selected desktop captures copied to the same relative
folder on O-PC. Touch ownership and cancellation exercised by the native
gesture test, not on a physical touch panel.

Reran the native suite including the repeated-address control and extra
assertions on rejected or pending traversals. 244 passed, zero failed.
After eliding the destination helper's redundant lifetime and documenting
its errors, the browser check and workspace all-target Clippy passed
with existing warnings. Both sessions used the existing target and pins.

## 2026-12-30 · Forward, X-PC

Based on cec5003. The first targeted library run passed 248 cases and
failed one: a direct X to D jump left Back aimed at the arrangement rather
than B. Kept that assertion. Aligned the last local-only bookmark when
rejoining the scope trail in both hosts. All 249 cases then passed, including
direct forward jumps to live pages, pending commits, exact repeated layout
visits after resume, stale branches and the keyboard and accessibility
routes. The 38 Graphshell workspace-editor forme_workspace tests passed.
Checked the product adapter with cargo check --lib --target
wasm32-unknown-unknown in ports/graphshell/web.

Built the native Turnstone binary and used a private Xvfb display with
xfwm4, D-Bus, lavapipe, XTest and a disposable profile. Right-clicking an
unavailable Forward with Arrange focused before any layout change invoked
the general context menu. After opening B and C and returning to A, both
right-click and hold on Forward showed » B and C followed by › D and › E.
Release left the choice open. Enter restored B beside C. Chose X in the
Back menu and B in the Forward menu; C stayed in place. Moving out and
back before release cancelled a press. Selecting E directly with the keys
and clicking Back reached D. A short Forward click restored the split.
Local captures and logs: Code/testing/turnstone/2026-12-30-forward-menu
on X-PC, with selected captures copied to the corresponding O-PC folder.

After fast-forwarding to 0c32858, the staged source patch was unchanged.
Rebuilt the native binary, reran the same Turnstone suite (250 passed,
zero failed), and rechecked the WebAssembly target. On a second disposable
profile the same three choices appeared for secondary click and hold.
Release kept A visible. Clicking the doubled item restored B and C.
The browser was compile-checked, not driven interactively; touch routing
was tested without a physical touch panel.
