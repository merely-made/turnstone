# Large graphs in the desktop app

**Status:** in progress, 2026-12-23.
**For:** the native app when a graph is a linked dataset instead of one
person's tabs. The map's own half is in Graphshell, in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-23_large_maps_plan.md`.
Run evidence: [receipts](archive_docs/receipts/2026-12-23_large_graphs_plan_receipts.md).

## Goal

Mark, 2026-12-22: "performance strategies (given that we might have to process
linked datasets that aren't just some guy's 1000 tabs, lets get to the big
numbers with no lag!)".

No target sizes were given. This plan uses the ones Mark ruled for tables on
2026-11-14 (`graphshell`, table projection plan): 10,000 pages gated, 100,000
measured.

## Done-conditions

Measured by `app::scale_tests::scale_table` in a release build, three links per
page:

1. At 10,000 pages, every step that repeats while a person works (a resting
   frame, a panning frame, the toolbar, the Roster, a key in the address bar,
   the snapshot a test reads) takes under 16 ms on the interface thread.
2. At 10,000 pages, opening an address and drawing the frame after it takes
   under 50 ms. The physics step that follows runs on its own thread and is
   timed apart (Finding 7).
3. Saving holds the interface thread for under 16 ms at 10,000 pages, whatever
   the file takes to write. The guarantees in `src/app/session_persistence_tests/`
   still hold.
4. At 100,000 pages the same table runs to the end, and its numbers are in the
   receipts.
5. Every held answer equals a fresh one after any edit.

## How it works

The rule is the same in every place: hold what was derived, hold the graph's
input keys it was read from, and ask `Graph::changes_since(key)` which pages
moved. `None` means read everything again.

### Address bar search

`ui::PageSearch` (`src/ui/page_search.rs`) keeps one row per page: its label,
host and address in lower case, sorted by last visit. A key press filters those
rows and stops at the number of suggestions it needs. An edit to the graph
replaces only the rows of the pages it touched. It used to build every page's
label and sort the whole graph at each key.

### Toolbar page list

`PageList` (`src/chrome_view/page_list.rs`) rebuilds when the graph or the
arranged pages change. Above 4,096 pages it does so only while the list is open,
because nothing else reads it.

### Roster

- `RosterRows` (`src/panes/roster/rows.rs`) reads the rows of the tab on show,
  and only when the structure, the names or the descriptions in the graph moved.
  It used to build all four tabs in every frame.
- Each tab keeps its own scroll position and its own focused row
  (`src/panes/roster/place.rs`), and draws only the rows in view through
  Cambium's `GridSpec`.
- The web Roster (`ports/graphshell/src/web_tree/roster.rs`) uses the same
  parts.

### Snapshot

`observe::snapshot` asks once for layout statistics that leave out the longest
path (`layout_stats_without_stretch`). It asked twice, and each time searched
the graph from every page.

### The map

`App::graph_pane_frame` draws through `mere-cartography`. What changed there is
in the Graphshell plan. Turnstone takes the GPU drawing path only in a build
with `canvas-gpu-nodes`, and `TURNSTONE_GPU_NODES=off` turns it off in such a
build. That feature adds drawing alone, with no library a normal build does not
already have. `canvas-gpu` adds the GPU physics engine on top (Finding 6).

### Measuring

`scale_table` is ignored by default. It builds a linked graph of each size and
times each step as the app runs it, with a time limit per step so a slow one
cannot hold up the rest.

| Variable | Default | Meaning |
|---|---|---|
| `TURNSTONE_SCALE_SIZES` | `1000,10000` | Pages, by run. |
| `TURNSTONE_SCALE_LINKS` | 3 | Links per page. |
| `TURNSTONE_SCALE_CEILING_MS` | 20000 | A step stops repeating past this. |
| `TURNSTONE_SCALE_ONLY` | all | Steps to run, by name. |
| `TURNSTONE_SCALE_RASTER` | off | `1` also draws the frame on the GPU and times it. |
| `TURNSTONE_SCALE_GPU` | on in a `canvas-gpu-nodes` build | `0` measures the default path in such a build. |
| `TURNSTONE_CAPTURE_DIR` | none | Where to write a picture of the frame. |

"physics step" is one step of the map's forces, run in place. The steps after it
hand physics to its own thread, as the app does, so "frame after opening" is what
the interface waits for.

For the interface around the map, the running app says what each layout cost.
With `RUST_LOG=turnstone::layout=debug`, every restyle and relayout logs its
style and layout time and how many nodes it covered, and every paint list logs
its time and length.

`scenarios/pane_layout.scn` puts the panes through the same work on a map of
1,000 pages: the map alone, the address bar, Roster, Inspect, Overview, Settings,
Arrange, Memory, Tabs, Search, and three panes together. Each opens, rests, is
used and closes. `scripts/report_pane_layout.py <scenario> <log>` turns the log
into a table with one row for each action. It needs the log of a run with
`RUST_LOG=turnstone::layout=debug,turnstone::shell::render=debug,turnstone::selfdrive=debug`.

## Findings

1. **2026-12-22.** The Roster could show only its first screen of rows. Its
   scroll position was always 0, and no key reached a row.
2. **2026-12-22.** A snapshot of 10,000 pages took 40.6 seconds, because the
   layout statistics measured the longest path from every page. Scenarios and
   diagnostics read a snapshot at every step.
3. **2026-12-22.** At 100,000 pages one panning frame on the default path took 92
   seconds, and drawing it failed in Vello.
4. **2026-12-22.** The GPU path drew links at full strength, which hid the map,
   and every distant page in the same blue.
5. **2026-12-23.** A save runs on the interface thread. It walks every page twice,
   reads the old graph file back, and writes the whole file as indented JSON,
   about 24 MB for 10,000 pages. About 90 places ask for a save, page loads and
   icons among them.
6. **2026-12-23.** `canvas-gpu` does not build. Cargo resolves the `cubecl` crates
   the GPU physics needs at `0.12.0-pre.3` with two macro crates at `pre.4`, and
   the rest cannot follow: `cubecl-environment` `pre.4` needs `rusqlite` 0.41,
   while Servo's storage crates need 0.38, and only one bundled SQLite can be
   linked. GPU drawing had been behind the same feature, so it was split out as
   `canvas-gpu-nodes`.
7. **2026-12-23.** One step of the map's forces takes about 0.1 seconds at 10,000
   pages and about 7 at 100,000. Nearly all of it is Seiche's `NodeExclusion`,
   which compares every page with every other on one thread. A map settles in up
   to 360 steps, so a large one moves in slow motion and keeps a core busy. The
   harness used to run that step inside "frame after opening" and read it as a
   slow frame.
8. **2026-12-23.** Most of the time spent drawing the default path went into one
   compute shader of the Vello fork. Every thread that flattened a curve
   reserved its output lines through a retry loop on one shared counter. With one
   atomic add in its place (`netrender-vello-shaders` 0.12.2, not published yet)
   the same picture of 10,000 pages takes 17 ms instead of 190, and 100,000 take
   69 instead of 1,837.

## Open

- **Saving** (done-condition 3): one worker writes the graph file in order, the
  browser-state and content-class passes read only the pages that changed, and
  an edit to page facets costs only the pages it touches.
- **For Mark:** whether the GPU drawing path becomes the default in a normal
  build. The numbers for both paths go in the receipts first.
- **For Mark:** the graph file could be compact JSON, another format, or be
  written less often.
- **For Mark:** Seiche's `NodeExclusion` (Finding 7) could compare each page only
  with those inside the force's reach. Seiche is its own repository.
- The first toolbar sync, the first address bar key and the first Roster links at
  100,000 pages take 0.1 to 0.6 seconds each.
- Scrolling the Roster takes 11 to 19 ms a step at every size. The cause has not
  been looked for.
- `canvas-gpu` builds again when `cubecl` and Servo agree on a `rusqlite`
  version (Finding 6).
- Smaller scans that remain: `src/app/navigation_caption.rs`,
  `src/a11y/project_app_capturing.rs`, `src/session/gc_orphan_image_blobs.rs`,
  `with_graph_pane` in `src/app/app_shell_chrome_config.rs`, and the set of
  arranged pages the toolbar builds at every sync.

## Progress

- 2026-12-23: The address bar search, the toolbar page list, the Roster, the
  snapshot, the split of GPU drawing from GPU physics, the layout timings and
  `scale_table` landed together. The library suite passed on macOS (1,770
  passed, 15 ignored) with Graphshell `804ca5ea`.
