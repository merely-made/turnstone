# Camera commands on the command pane

**Date:** 2026-12-01
**Status (2026-12-08):** P1 and P2 landed.

`Toggle isometric view`, `Orbit left`, `Orbit right` and the tilt command ran
and left the picture unchanged. Found while taking the README captures.

## Phases and done-conditions

- **P1, the commands change the pane's saved view.** Done when a test
  toggles, orbits and tilts, runs the pane's next pass, and finds the tilt and
  yaw still there; the palette reports the toggle from the same pane's view;
  and a headed capture after `Toggle isometric view` shows the reclined
  ground. Landed 2026-12-01.
- **P2, the remaining writes through the compatibility `Deref`.** Done when
  `ToggleHeightByDegree` writes the command pane's graph and a test with a
  second graph active through the runtime cursor finds the change on the
  pane's graph only. Landed 2026-12-08.

## Findings

- 2026-12-01: `Action::ToggleIsometric`, `Action::OrbitBy` and
  `Action::TiltBy` in `src/app/app_write_note.rs` wrote the active runtime's
  working canvas. `GraphPaneViews::install`
  (`src/app/runtime_pool/graph_pane_views_forme_region.rs`) puts the pane's
  saved viewport back before every pane pass, tilt and yaw included. The
  change lasted until the next frame. `FitView` had the same defect and has
  the same fix (`fit_command_survives_the_next_pane_viewport_install`).
- 2026-12-01: `src/app/command_invocation.rs` judged the toggle by the
  working canvas, which holds whichever pane had the last pass. With two
  panes on one graph it could report "isometric view did not change" for a
  toggle that worked. It now reads the command pane's saved viewport.
- 2026-12-01: the three arms now go through `edit_command_pane_camera`
  (`src/app/fold_arms.rs`): `graph_command_pane`, then `with_graph_pane`, which
  installs, runs the change and saves. With no graph pane to own a view it
  falls back to the working canvas, as before.

- 2026-12-08: the active runtime can differ from the command pane's graph:
  `GraphRuntimePool::activate` moves the cursor without touching focus, as
  the saved-source test `opening_saved_source_uses_the_focused_panes_graph`
  already exercises. `ToggleHeightByDegree` wrote the cursor's canvas, so it
  could flip a graph no pane in view showed.

## Progress

- 2026-12-01: P1 landed. Test:
  `camera_commands_survive_the_next_pane_viewport_install`.
- 2026-12-08: P2 landed. `toggle_command_pane_height_by_degree`
  (`src/app/fold_arms.rs`) writes the command pane's graph, falling back to
  the cursor's only with no graph pane. Height-by-degree is canvas state, so
  it needs no pane pass. Test:
  `height_by_degree_flips_the_command_panes_graph_not_the_cursor`.
- Receipts: `archive_docs/receipts/2026-12-01_pane_camera_commands_plan_receipts.md`.
