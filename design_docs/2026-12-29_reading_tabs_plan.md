# Reading tab size

Status 2026-12-29: landed. [Synthesis D126](2026-12-01_graphshell_synthesis_plan.md#decisions)
refines D9 for reading tabs within a tile.

## Phases and done-conditions

### P1. Tab layout and hit testing

Use 24 logical pixels per reading tab and cap its width at 180. Keep the
side strip within its narrower allocation. Done when desktop placement
and the shared reading styles agree, short labels use less space, a long
title remains identifiable and the close control stays separate from
dragging. Preserve hidden singleton strips, scaling and unrelated headers.

## Findings

- 2026-12-30: [D127](2026-12-30_arrangement_history_plan.md) supersedes the earlier observation about Back. Named Open now counts as one compass step.

- 2026-12-29: [Read placement](../src/workbench_tiling.rs) used a measurement
  shared with Roster. Read lays out the reading toolbar and the document
  below the strip. A stylesheet change alone would leave unused space.
- 2026-12-29: [Desktop Read](../src/workbench_pane/workbench_view.rs)
  uses a tab bar and [browser Read](../ports/graphshell/src/web_tree/forme/tiles.rs)
  uses Frisket. Both consume the Turnstone host sheet. The surrounding
  pane header has its own metrics.
- 2026-12-29: [Host rules](../src/cambium_host.css) scope the new
  measurements to Read. The browser tab bar also needs to reset the
  surrounding frame's minimum height and flex basis. The native row
  reserves a logical height before applying the pane's scale.
- 2026-12-29: The [named opener](../src/panes/named/native.rs) captures
  the current location **after** installing the saved layout. This updates
  the active history entry rather than appending a visit. The
  [compass](../src/scope_navigation.rs) follows the active showing's trail,
  page history and scope history. Opening B/C from A therefore does not
  guarantee that Back leads to A. D125 and navigation remain unchanged.
- 2026-12-29: In a three-document stack, closing the first while the
  second was selected moved selection to the third. The close target was
  correct. Platen's `Stack::remove` in `workbench/tree.rs` keeps the
  active index unless it falls past the end. This is separate from
  tab measurement. The Platen dependency was left unchanged.

## Progress

- 2026-12-29: traced the desktop allocation, paint and hit regions and
  the browser's inner stack.
- 2026-12-29: P1 applied compact tab dimensions to the
  [shared style tokens](../src/control_sheets/cambium_host.rs) and desktop
  placement. The [geometry regression](../src/workbench_pane/tests/tab_size.rs)
  checks painted controls and their hit areas.
