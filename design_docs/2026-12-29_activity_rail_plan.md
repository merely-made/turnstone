# Activity rail and placement

Status 2026-12-29: landed. [Synthesis D124](2026-12-01_graphshell_synthesis_plan.md#decisions) governs both hosts.

## Decisions

D124 refines how activities are presented. It does not change which roles an
application admits, the authority of a document showing, or what a pane follows.
A pane instance owns its state; the rail does not own a second copy.

## Phases and done-conditions

### P1. Base and placement

Keep a tiled anchor within the outer workspace. Its stack, not the current
focus, owns the base role. Restore old records by stable identity, independently
of display order. Keep normal tabs, floats and split ratios when switching.
Use the same placement in personal and named records. A constrained display
must never replace this arrangement. Done when focus, split, move, restore and
small-window tests distinguish the base from a secondary pane of the same kind.

### P2. Interaction

Project the admitted activities and three commands. Use one placement action
for pointer, keyboard and accessibility. Place beside the base, into a measured
drop target or in a new window. Keep non-rail placement commands. Done when
each admitted activity renders, repeat switching preserves Map, Read and
Inspect state, drag cancellation leaves the layout alone, and actual interaction
checks distinguish active from merely visible.

## Findings

- 2026-12-29: [WorkspaceRecord](../src/panes/record.rs) remembers the last
  Map or Read for navigation. That is not a base role. The native Read command
  can open a selected member. It cannot implement an activity switch.
- 2026-12-29: [Host selection](../src/application/selection.rs) admits Memory,
  Places and Settings only on native. Browser placement uses its existing
  admitted roles and detached presenter.
- 2026-12-29: [The shared layout](../src/panes/activity.rs) identifies a
  stack by a surviving tab. A split can change every path to a stack. Moving
  or removing the anchor retains the role on a peer; moving a whole stack
  keeps its identity. A legacy record without the role prefers the oldest
  Map or Read, then the oldest stage station. Explicit placements carry their
  station ids so the [drawer](../src/panes/drawer.rs) does not claim a split
  containing only Inspect. Hidden manual duplicates still need a tab strip.
- 2026-12-29: [Web source binding](../ports/graphshell/src/web_tree/source_binding.rs)
  must distinguish the last publisher from the painted view. A Read pane
  covered by its follower can still supply the current document.
- 2026-12-29: The native keyboard path checks whether focus left a menu on
  sync. [Opening a placement menu](../src/chrome_view/activity_button.rs)
  must hand focus to its first item, as a normal toolbar menu does.
- 2026-12-29: When the keys are in Inspect, [saving the focused tab](../src/panes/store.rs)
  alone loses the publisher on restart. Reuse the record's Map/Read identity
  from the primary space's [focus history](../src/panes/blueprint/context.rs).
  Restore its context without showing it. A pinned source still takes precedence.
- 2026-12-29: Listing every covered rail activity in a constrained switcher
  squeezes deliberate panes into unreadable tabs. [The compact projection](../src/panes/fit.rs)
  can show one switch for a rail-controlled base. Keep every tab when the
  rail is hidden or when a manual tab or duplicate needs its own control.

## Progress

- 2026-12-29: traced the commands, layout, presentation and save boundaries.
- 2026-12-29: implemented shared placement and restore, active indication,
  native and browser input, and independent window requests.
- 2026-12-29: restored a covered publisher at startup and on named arrangement
  recall. Kept the compact switcher for the actual panes and the rail for
  switching the base. Hiding the rail brings back the ordinary tabs.
