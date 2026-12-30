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
