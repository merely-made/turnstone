# Back and Forward menus

**Status, 2026-12-30:** Landed. [Synthesis](2026-12-01_graphshell_synthesis_plan.md) D128–D129.

## Phases and done-conditions

- Destinations. Show the current tab's earlier or later pages and
  arrangement crossings together, ordinary Back or Forward first. A
  selected row identifies the exact visit, even with repeated labels.
  Jump directly and keep the reverse path.
- Interaction. Right click, hold and keyboard context open the same menu.
  A short press still takes one step. A cancelled or consumed hold never
  navigates on release. Identify a wider step visually and by name.
- Forward. Use the saved name and placement on the entered side. Only
  show the active Forward branch. A tab step leaves its peers intact.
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
  path. A repeated label is not an identity. A [live jump](../src/content/live_views/history_menu.rs)
  requests just the selected address and moves the cursor on commit.
  An earlier occurrence of the current URL needs only a cursor move.
- 2026-12-30: The [desktop button](../src/chrome_view/history_button.rs)
  holds the Back and Forward actions until release. A 500 ms hold consumes the
  press through release. The [browser adapter](../ports/graphshell/src/web_tree/scope_navigation/history_menu.rs)
  uses the shared button's measured bounds and cancels its default click
  on a consumed or abandoned hold.

- 2026-12-30: [Crossings](../src/panes/named/history.rs) are attached
  to the child visit. That visit is the origin going back and the destination
  going forward. Walking the lineage cursor, rather than enumerating the
  saved layouts, excludes a replaced forward branch.

- 2026-12-30: A direct Forward jump from X past B to D has to
  [align both cursors](../src/panes/named/history/menu.rs). X was
  already in B's tab before the arrangement opened. Returning to B
  replaces that bookmark; advancing to D then moves the wider cursor.
  Stopping at the first unmatched page left Back aimed at A instead of B.
  Both hosts now use the last local bookmark when rejoining the shared
  path, without showing intermediate documents.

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
- 2026-12-30: Recorded D129 and extended the menu checks to Forward.
- 2026-12-30: Shared selection, gesture handling, accessibility and
  traversal across the two menu directions. Added regression controls
  for repeated names, stale branches, live commits and the return path
  after jumping past a local-only page.
- 2026-12-30: Verified Forward after integration. Both gestures leave
  the menu open on release. Keyboard and pointer choices take the selected
  tab step or restore the named split. Checked the browser model and
  WebAssembly build separately from the desktop interaction.
