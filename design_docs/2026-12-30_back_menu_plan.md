# Back menu

**Status, 2026-12-30:** Landed. [Synthesis](2026-12-01_graphshell_synthesis_plan.md) D128.

## Phases and done-conditions

- Destinations. Show the current tab's earlier pages and arrangement
  crossings together, ordinary Back first. A selected row identifies the
  exact visit, even with repeated labels. Jump directly and keep Forward.
- Interaction. Right click, hold and keyboard context open the same menu.
  A short press still goes back once. A cancelled or consumed hold never
  navigates on release. Identify a wider step visually and by name.
- Verify retained and live pages, deep and stale targets, pending navigation,
  keyboard and pointer actions, cancellation, desktop rendering and the
  browser adapter.

## Findings

- 2026-12-30: [Desktop input](../src/shell/input/shell_deliver_press.rs)
  dispatched Back on press. The shared compass has a retained Back control;
  use its actual bounds rather than inferring them from toolbar position.
  [Arrangement history](../src/panes/named/history.rs) identifies edges
  by their child visits. Reader trails are independent per showing.

- 2026-12-30: [Both hosts](../src/panes/named/history/menu.rs) build
  the list from one showing and the active path of the scope cursor.
  Each layout jump checks the selected child visit on a copy of that
  path. A repeated label is not an identity. A [live jump](../src/content/live_views/back_menu.rs)
  requests just the selected address and moves the cursor on commit.
  An earlier occurrence of the current URL needs only a cursor move.
- 2026-12-30: The [desktop button](../src/chrome_view/back_button.rs)
  holds only the Back action until release. A 500 ms hold consumes the
  press through release. The [browser adapter](../ports/graphshell/src/web_tree/scope_navigation/back_menu.rs)
  uses the shared button's measured bounds and cancels its default click
  on a consumed or abandoned hold.

## Progress

- 2026-12-30: Recorded the Back menu rule and its relation to D127.
- 2026-12-30: Connected the shared rows to retained readers, live pages
  and arrangement traversal. A chosen stop is rechecked against the
  current history. Ordinary Back and Forward still use D127.
- 2026-12-30: Connected secondary click, press and hold, and keyboard
  context to the same menu, with explicit page and layout action names.
  Verified the desktop menu with the A, B/C and X documents.
- 2026-12-30: Verified deep and repeated page and layout choices,
  refused and pending navigation, hold cancellation, accessibility and
  keyboard routing. Checked the browser workspace model and WebAssembly
  compilation separately from the headed desktop run.
