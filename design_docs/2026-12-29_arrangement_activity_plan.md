# Opening a named arrangement

Status 2026-12-29: landed. [Synthesis D125](2026-12-01_graphshell_synthesis_plan.md#decisions) governs the desktop and browser editors.

## Decisions

[Synthesis D125](2026-12-01_graphshell_synthesis_plan.md#decisions)
refines D85, D90 and D124 for named Open. The arrangement decides what
documents are visible. The opening choice decides which activity is shown
in its base stack. D91 still governs missing required contents.

## Phases and done-conditions

### P1. Opening choice and editor

Keep one opening preference per named layout. A new draft starts on Current
activity. Show the admitted rail activities, undo, redo, discard and apply
changes through the ordinary editor. Recapturing the placement must leave
the preference alone. Done when an older layout retains its saved opening
activity and an unavailable preference can be corrected without losing it.

### P2. Restoring the workspace

Validate both levels on a candidate. Choose the base without moving a peer,
changing the graph selection or carrying the previous document into the
saved reading layout. Keep valid explicit sources ahead of following the
active pane. Done when Read shows the saved documents, a retained follower
keeps its source when possible, a missing required pane still refuses the
open and both host paths use the same resolution.

## Findings

- 2026-12-30: [D127](2026-12-30_arrangement_history_plan.md) supersedes the earlier observation about Back. Named Open now counts as one compass step.

- 2026-12-29: [Named placements](../src/panes/named/placement.rs) store a
  whole workspace record. The active base, keyboard focus and last source
  are distinct. The previous opener restored all three verbatim.
- 2026-12-29: [Back](../src/scope_navigation.rs) follows the reader's own
  history before the scope trail. Opening a named layout isn't a visit from
  one document to another. [Reading tabs](../src/workbench_pane/workbench_view.rs)
  select individual showings in a stack. The split tree is above those tabs.
  Neither nested layouts nor changes to Back were agreed here.
- 2026-12-29: [Opening choices](../src/panes/named/opening.rs) come from
  the rail's pane entries. An absent field means the exact old snapshot.
  Capture resolves that older activity before replacing the placement.
  The editor warns of an unavailable activity before Open can hide Arrange.
- 2026-12-29: [WorkspaceRecord](../src/panes/record.rs) can keep keyboard
  focus on a saved split while changing the publisher in the base. A
  retained pane can reuse its personal state if its identity is free or
  already in the base. A matching peer remains a separate showing.

## Progress

- 2026-12-29: traced both hosts, source bindings and the placement format.
- 2026-12-29: P1 added the per-arrangement choice to the shared desktop
  and browser draft, including undo, redo and the legacy read path.
- 2026-12-29: P2 resolves the base on the validated candidate and restores
  the arrangement's own reading layout in both hosts.
