# Arrangement history

**Status, 2026-12-30:** Landed. [Synthesis](2026-12-01_graphshell_synthesis_plan.md) D127.

## Phases and done-conditions

- Compass. Opening a named arrangement records one crossing in the personal
  trail, including when only the split changes. Back and Forward recover
  both ends without consulting a later version of the catalog. A refused
  open or traversal leaves both the workspace and the cursor alone.
- Tab history. The doubled arrow returns to the previous arrangement ahead
  of the incoming page's older history. A direct command reaches the older
  page within the tab. Ordinary newer links still get the single arrow.
- Check desktop and browser routing, personal persistence, repeated visits,
  branching, focus, missing views, and the rendered A to B/C round trip.

## Findings

- 2026-12-30: Both [desktop](../src/panes/named/native.rs) and
  [browser](../ports/graphshell/src/forme_workspace/named.rs) captured the
  restored place over the origin. Neither appended a compass visit. The
  [compass](../src/scope_navigation.rs) preferred any available local page,
  including one visited before the arrangement opened.

- 2026-12-30: The [scope trail](../src/panes/named/history.rs) has one
  cursor. The child visit identifies a crossing, even if the split changed
  at the same place. Each side stores only a placement. It does not embed
  another trail or a copy of the catalog. Replay uses the same graph,
  workspace, binding and document checks as named Open.
- 2026-12-30: [Remembering a new showing](../src/reading_view/views.rs)
  can copy the previously active trail. That is useful for a link, but
  wrong on first focus after opening a split. Initialize each missing
  lineage at its own page, including unfocused tabs. Preserve existing
  lineages. The [desktop opener](../src/panes/named/native.rs) identifies
  the visible publishing reader even when Arrange has keyboard focus.
- 2026-12-30: [Live surfaces](../src/content/live_views.rs) can attach
  after the layout opens. Preserve the showing's cursor on the first link
  rather than changing the original document named by the arrangement.

## Progress

- 2026-12-30: Recorded the crossing rule and the distinction between
  restoring a layout and stepping a showing's own lineage.
- 2026-12-30: Connected named Open, Back and Forward to the same trail
  on both hosts. Exposed **Previous page in this tab** and **Next page in
  this tab** in Panes when available, and in the desktop command palette.
  Protected newer links and pending traversals from falling through.
- 2026-12-30: Verified the desktop round trip with local documents and a
  cold personal layout without a catalog. Checked the browser workspace
  model and WebAssembly build. Saved placements survive constrained display
  as tabs and return to columns when space permits.
- 2026-12-30: [D128](2026-12-30_back_menu_plan.md) adds direct choices from Back alongside the single-step commands.
