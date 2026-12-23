# Large graphs in the desktop app

**Status:** in progress, 2026-12-23.
**For:** the native app when a graph is a linked dataset instead of one
person's tabs, and Companion, whose map had to keep up at 500 pages first. The
map's own half is in Graphshell, in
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

### The Overview

The picture and the elements around it are separate (`src/swatch_pane/overview.rs`),
so pages that move repaint a picture and lay nothing out.

- The picture is one drawing. `Canvas::outline` in Graphshell brings a held list
  of places and links up to date and says what moved. Cambium's `GraphCanvas`
  draws the links as one path and the pages as one path for each colour. It draws
  again only when places, pages, a page's state, the size of a dot or the limit on
  links changed.
- A click opens the page nearest to it, within 22 pixels, which the drawing itself
  answers. Every page can be opened without having an element.
- A limited number of pages also get a button, for the keyboard and for screen
  readers: all of them on a small map, else the selected page, the focused one, the
  pages the selected one links with, then the most linked. The label says how many
  ("Graph minimap, 64 of 1000 pages").
- Buttons follow their pages when the choice changes, when the map comes to rest,
  and once every 30 frames while it moves.
- `PageRead` (`src/sections.rs`) holds an answer about pages until a page, a visit,
  a stored fact or a download changes. The lists under the picture use it, and so
  does the toolbar's count of downloads, which walked the whole graph at every sync.

| Setting | Default | Meaning |
|---|---|---|
| `overview.buttons` | 64 | Most pages with a button. |
| `overview.links` | 4096 | Most links drawn. Past it, an even sample of them is. |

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

### Companion's checkpoints

A session keeps a full copy of its graph in its log for every 1,000 changes, so
that opening it does not replay all of them. `store_changes`
(`ports/graphshell/src/web_capture.rs`) writes that copy ahead of time, from the
halfway mark on, and lets the browser draw between two pieces of it. The copy a
save makes at the full interval stays, for hosts that never write ahead. The
steps themselves are `MereHost::checkpoint_ahead` in Graphshell and
`GraphSession::checkpoint_ahead` in Mere. Reading the visits that wait to be saved
rests in the same way before each stored batch
(`ports/graphshell/src/capture/stored_encounters.rs`).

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
7. **2026-12-23.** One step of the map's forces takes about 0.06 seconds at 10,000
   pages and about 4 at 100,000. Nearly all of it is Seiche's `NodeExclusion`,
   which compares every page with every other on one thread. A map settles in up
   to 360 steps, so a large one moves in slow motion and keeps a core busy. The
   harness used to run that step inside "frame after opening" and read it as a
   slow frame.
8. **2026-12-23.** Most of the time spent drawing the default path went into one
   compute shader of the Vello fork. Every thread that flattened a curve
   reserved its output lines through a retry loop on one shared counter. With one
   atomic add in its place (`netrender-vello-shaders` 0.12.2, on crates.io)
   the same picture of 10,000 pages takes 17 ms instead of 190, and 100,000 take
   69 instead of 1,837.
9. **2026-12-23.** Any change to the interface styles and lays out the whole
   window's document again. That is about 250 elements with only the map open, and
   takes 35 to 40 ms on an eight-core desktop. Styling is 2 to 4 times the cost of
   layout. Opening a pane does it 4 or 5 times, which makes 0.08 to 0.19 seconds,
   and closing one 3 times. At 1,000 pages the Overview was far above the rest. It
   held an element for each page it drew, and every frame in which pages or the
   map moved changed them, so each such frame cost about 0.12 seconds and opening
   it over 2 seconds. Drawn as one picture, it opens in 0.05 seconds, and four
   drags of the map in five lay nothing out. Tables:
   [receipts](archive_docs/receipts/2026-12-23_large_graphs_plan_receipts.md).
10. **2026-12-23.** Companion stopped for 0.15 to 0.2 seconds once in every
    measured run at 500 pages. Every 1,000 changes a session copies its graph into
    its log, and it did that in one go: it digested the whole history, wrote every
    page's facts out as JSON and hashed the result. Written ahead in pieces, the
    longest frame went from between 107 and 469 ms to between 41 and 59 on a busy
    machine.

## Open

- **Saving** (done-condition 3): one worker writes the graph file in order, the
  browser-state and content-class passes read only the pages that changed, and
  an edit to page facets costs only the pages it touches.
- **For Mark:** whether the GPU drawing path becomes the default in a normal
  build. The numbers for both paths are in the receipts.
- **For Mark:** the graph file could be compact JSON, another format, or be
  written less often.
- **For Mark:** Seiche's forces with a limited reach (Finding 7) can compare each
  page only with those inside it. Tried in a copy of Seiche, a whole step at
  10,000 pages takes 6.3 ms instead of 44.5, and at 100,000 pages 0.18 seconds
  instead of 6.1. Pages end in exactly the same places. Seiche is its own
  repository and is unchanged.
- Laying out only what changed is Cambium's and Genet's work, in
  `cambium/design_docs/cambium_docs/implementation_strategy/2026-10-17_incremental_relayout_adoption_plan.md`.
- The first toolbar sync, the first address bar key and the first Roster links at
  100,000 pages take 0.1 to 0.6 seconds each.
- Scrolling the Roster takes 9 to 12 ms a step at every size. The cause has not
  been looked for.
- Companion draws the whole window at every refresh, also when nothing moves
  (`wants_frame` in `ports/graphshell/src/web_tree/rest.rs`).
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
- 2026-12-23: The Overview is one drawing with a limited number of buttons, on
  Cambium `b28f4c6a` and Graphshell `196cff09`. The library suite passed on macOS
  (1,787 passed, 15 ignored).
- 2026-12-23: Companion writes its checkpoints ahead of time, in pieces. The
  layout costs of every pane and the calm table are in the receipts.
