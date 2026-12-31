# Large graphs in the desktop app

**Status (2026-12-31).** In progress. The default Companion pacing run now covers a page write on O-PC.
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
  links changed. A path may cover the whole window: Netrender draws in tiles and
  gives each tile only the parts of a path that reach it.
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

### The interface around the map

A window holds two documents. One has its panes with their tabs and dividers, the
other its toolbar. Each keeps one layout for as long as the window is open
(`RetainedLayout` and `RetainedSubtreeLayout` in `src/ui.rs`).

**Layout**

- `LiverySnapshot` (`src/ui/livery_snapshot.rs`) holds Cambium's `OwnedLayout`, the
  one Cambium's own hosts use. A change styles the elements its rules can reach and
  lays out the boxes that it moved. A new window size lays everything out, and a
  new stylesheet styles everything.
- A pane belongs to the window's layout from the moment it is created
  (`pane_scene_by_kind`), and fills its tile with `width:100%;height:100%`
  (`panes::WHOLE_SLOT`). So a pane that opens, and a window that changes size, are
  laid out once. The Roster's columns and the Overview's picture are still sized in
  pixels, which takes a second, smaller pass.
- `Changes` (`src/ui/changes.rs`) collects what a document changed since the layout
  last looked, leaving out what belongs to another window. A document has one log
  for all its windows and empties it once a frame. A layout that missed a part of
  it, or has more than 4,096 changes waiting, starts over.
- In the library tests every kept layout is compared with a fresh one: the styles,
  and the place of every element.

**Pointer**

- Livery says what is under the pointer. It follows stacking order, transforms,
  clips and `pointer-events`.
- `Pointer` (`src/ui/pointer.rs`) marks that element, so `:hover` rules apply in the
  panes and the toolbar. It asks again after the pointer, a scroll position or the
  layout changed. A style that takes its own element from under the pointer stays
  until the pointer moves, so the two cannot alternate.
- `Shell::follow_pointer` (`src/shell/pointer_over.rs`) does this once for each round
  of window events, and not while a drag is going on. The panes get the pointer only
  where the toolbar does not cover them.
- An element is also marked as focused (`:focus`): in a pane always, in the toolbar
  only when a key or a screen reader put the focus there.

**Accessibility tree**

`Shell::refresh_a11y_tree` builds the tree once something reads it: a screen reader,
a script that has page content to look at, or `TURNSTONE_PROFILE_EAGER_A11Y`. Until
then it only keeps the places of hosted pages up to date.

### Snapshot

`observe::snapshot` asks once for layout statistics that leave out the longest
path (`layout_stats_without_stretch`). It asked twice, and each time searched
the graph from every page.

### The map

`App::graph_pane_frame` draws through `mere-cartography`. What changed there is
in the Graphshell plan.

The map is drawn on the GPU path by default. `canvas-gpu-nodes` is a default
feature: it adds drawing alone, with no library the build did not already have.
`canvas-gpu` adds the GPU physics engine on top (Finding 6). The other path draws
the map in these cases:

- **Settings → Draw the map on the graphics card** is off (`appearance.gpu_map`).
  The app keeps the device and asks the setting in every frame, so the switch
  shows at once.
- The device lacks what the drawing needs. `GpuNodeDevice::lacking` names it, and
  `Shell::bind_node_device` then binds nothing.
- `TURNSTONE_GPU_NODES=off`, for one run.
- The map is in a lens window, which only ever used the other path.

### A frame that outgrew its buffers

Vello finds out how much room a frame needed after drawing it. When a buffer was
too small, the shaders stop, the target keeps its old picture and Vello makes the
buffer larger for the next frame. The window used to drop such a frame and ask for
nothing, so the old map stayed until something else moved (Finding 11). Now
`NativeFrameQueue::may_draw_again` asks for the frame again, up to 8 times in a
row for one window, and a frame that shows clears the count. A picture that was
to be saved from that frame waits for the next one.

### Saving

A save has a part that must read the live graph and a part that only writes. The
first part runs on the interface thread and looks at the pages that changed since
the last save:

- `Settled` (`src/app/runtime_pool/settled.rs`) holds a copy of the graph and of
  the browser states as they were when their facts were last written. A graph
  shares its pages between copies, so `pages_since` finds an edited page by
  comparing addresses, also after edits that move no input key.
- `write_web_states_since` writes the scroll position, zoom, form drafts and
  viewer of the pages whose state or stored facts differ from that copy.
- `content_classes::reconcile_since` works out the class facts of those pages and
  writes the ones that differ.
- `graph_facets::edit_canvas_facets` hands the graph only the pages an edit
  touched. It makes a trial copy of the graph only when an edit changes linked data
  properties, the one kind the graph can refuse.

At 10,000 pages this part takes 2.7 ms where it took about 120, and at 100,000 it
takes 38 where it took about 1,700. With the copy of the graph and the session's own
files, a save holds the interface thread for 5 ms at 10,000 pages and 133 at
100,000.

The second part runs on a thread of its own, "session-save":

- `SessionSaves` (`src/shell/session_saves.rs`) writes one save at a time. A save
  asked for while another is being written waits, and asking again for the same one
  changes nothing, so a burst of page loads becomes one more save.
- After each save the thread rests, so that writing takes at most
  `saving.busy_percent` of the time while changes keep coming (20 by default).
- `SessionSave` (`src/session_save.rs`) carries a copy of the graph that shares its
  pages with the live one. Browsing goes on while it is written.
- Each save takes a number when it is prepared
  (`SessionPersistence::next_order`). One that is older than what is on disk
  writes nothing.
- The facts are written first, then the graph. A failure leaves the graph file as it
  was, and the lock file still keeps a second process out.
- A save may not drop a recorded operation of the Alembic. That check compares
  with the graph this process wrote last, as long as both files are as it left them,
  and reads them again otherwise. It ends at once when neither graph has coverage
  limits and the old one has no operation.
- The writing thread names the image files no page uses any more. The interface
  thread deletes those that are still unused.
- `graph.json` is written without indentation, which takes a quarter off its size.
  Files with indentation still load.

These wait until every save is on disk: closing the app, switching or deleting a
session, taking a result from the Alembic, and the end of a scripted run.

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
| `TURNSTONE_SCALE_GPU` | on | `0` measures the other drawing path. |
| `TURNSTONE_CAPTURE_DIR` | none | Where to write a picture of the frame. |

A drawing that outgrew its buffers is repeated until it fits before it is timed,
and is never counted. The first drawings of the Overview are the exception, since
they are what is measured: "first overview" is its first frame on the interface
thread, "overview" a later one, and with `TURNSTONE_SCALE_RASTER=1` twelve rows
"overview drawing" give each drawing with the renderer's own parts. "physics step"
is one step of the map's forces, run in place. The steps after it
hand physics to its own thread, as the app does, so "frame after opening" is what
the interface waits for.

For the interface around the map, the running app says what each layout cost.
With `RUST_LOG=turnstone::layout=debug`, every restyle and relayout logs its
style and layout time and how many nodes it covered, and every paint list logs
its time and length.

What a drawing cost in the renderer is logged as "native raster profile" with
`RUST_LOG=turnstone::shell::render=debug`: images, tiles, putting the tiles
together and the GPU's drawing, for a whole picture and for a cropped one.

`scenarios/pane_layout.scn` puts the panes through the same work on a map of
1,000 pages: the map alone, the address bar, Roster, Inspect, Overview, Settings,
Arrange, Memory, Tabs, Search, and three panes together. Each opens, rests, is
used and closes. `scripts/report_pane_layout.py <scenario> <log>` turns the log
into a table with one row for each action: how often it laid out, the style and
layout time of the whole step, and how long the interface thread worked on the
step's middle and longest frame. It needs the log of a run with
`RUST_LOG=turnstone::layout=debug,turnstone::shell::render=debug,turnstone::selfdrive=debug`.

## Findings

- 2026-12-31. Companion's pacing scenario counts rendered frames. The
  interaction loop in `qualify-pacing.mjs` waits at least 200 ms between
  steps. A fast display can finish before the first page write at step 60.
  The driver now schedules it between the first drag and open, then every
  60 steps. Receipts count steps and write attempts separately from completions.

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
6. **2026-12-23.** `canvas-gpu` did not build. Cargo resolved the `cubecl` crates
   the GPU physics needs at `0.12.0-pre.3` with two macro crates at `pre.4`, and
   the rest could not follow: `cubecl-environment` `pre.4` needs `rusqlite` 0.41,
   while Servo's storage crates need 0.38, and only one bundled SQLite can be
   linked. GPU drawing had been behind the same feature, so it was split out as
   `canvas-gpu-nodes`. Later that day `57c312a8` vendored `cubecl-metal` without
   its SQLite, and `canvas-gpu` compiles again. Nobody has run it since.
7. **2026-12-23.** One step of the map's forces took about 0.06 seconds at 10,000
   pages and about 4 at 100,000. Nearly all of it was Seiche's `NodeExclusion`,
   which compared every page with every other on one thread. A map settles in up
   to 360 steps, so a large one moved in slow motion and kept a core busy. Seiche
   `e63d3ed` compares each page with those near it only. The harness used to run
   that step inside "frame after opening" and read it as a slow frame.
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
    With the layout kept between changes, selecting a page takes 5 ms where it took
    33, a letter in the address bar 6 where it took 40, and closing a pane 7 to 26
    where it took 26 to 76.
10. **2026-12-23.** Companion stopped for 0.15 to 0.2 seconds once in every
    measured run at 500 pages. Every 1,000 changes a session copies its graph into
    its log, and it did that in one go: it digested the whole history, wrote every
    page's facts out as JSON and hashed the result. Written ahead in pieces, the
    longest frame went from between 107 and 469 ms to between 41 and 59 on a busy
    machine.
11. **2026-12-23.** The drawings that "failed" in the first table outgrew Vello's
    buffers, and the harness read a zoomed-in map of 10,000 pages as drawn when its
    picture was still the whole map. In the app the same thing shows as an old map
    that stays after a jump, a few frames long, the first time a view needs more
    room. Found by reading the code and in the harness; it was not seen in the
    running app.
12. **2026-12-23.** Finding what a press landed on took 47 ms among 1,000 elements
    and over a second among 4,000. For each element it searched the document from
    the top to add up the moves of its parents. Livery's search takes 1.3 and 6.6 ms
    and gave the same answer at every point tried.
13. **2026-12-23.** The accessibility tree was built in every frame, 3 to 8 ms on
    T-PC, also when nothing had ever read it.
14. **2026-12-23.** No hover style ever showed in the panes or the toolbar, because
    the pointer's place never reached their styles. The toolbar's icons carry names
    for hover and focus, and those did not show either. Cambium had a second fault: a
    hover style reached an element only when the pointer was on the element itself,
    and not on the text inside it (fixed in `ef962e15`).

15. **2026-12-23.** A pane that opened was laid out twice: by itself first, with a
    text system that read the system's fonts again, and then in the window. Every new
    size was laid out twice as well, because a pane wrote its tile's size into its own
    root after the window had been laid out. Now the frame that opens Settings takes
    92 ms to prepare where it took 158, Arrange 156 where it took 227, and Inspect 61
    where it took 118.
16. **2026-12-23.** The Overview of 10,000 pages was never drawn in a window of 2560
    by 1600 pixels. Netrender draws in tiles of 128 pixels, and gave every tile the
    whole of each path that touched it. The Overview draws all its links as one path
    and its pages as another, so by Vello's estimate the frame came to 23.9 million
    lines, over its limit of 16.8 million, and the window kept its old picture. At
    1,000 pages the picture did appear, but Vello's buffers had to grow for it first,
    which held the first frame up for 0.13 to 1.3 seconds. Netrender `64cc83d9` gives
    each tile only the parts of a path that reach it. The first drawing now takes 3
    to 50 ms at 1,000 pages, 127 at 10,000 and 143 at 100,000. The Overview had been
    checked at 1,000 pages only.

## Open

- **For Mark:** every save writes the whole graph file again, 17 MB for 10,000
  pages. Another format, or adding only what changed, would cut that. Neither is
  needed for the interface to keep up.
- The first save after opening a session still reads the old file back for the
  operation check, on the writing thread.
- **For Mark:** drawing the map on the GPU path by default, and Seiche's faster
  forces on its main, went ahead on the project coordinator's word while Mark was
  away. So did the change to paths in Netrender (Finding 16). Mark has not ruled on
  any of them. Each goes back with one change: the default of `gpu_map` in Mere's
  `ApplicationSettings`, a revert of Seiche `e63d3ed`, and a revert of Netrender
  `64cc83d9`.
- Some steps still lay out for longer than two frames at 1,000 pages: opening
  Settings (51 ms), Arrange (111) or three panes at once (164), the Roster's other
  tabs (29 to 33) and its divider (40), and a new window size with three panes open
  (65). Styling a new element takes about 0.1 ms on T-PC. Livery works out each
  element's style twice, and a new size styles everything again, also when no rule
  asks for the size.
- The first drawing of the Overview at 10,000 pages and more takes 0.13 to 0.14
  seconds, 0.10 to 0.12 of it in Vello, whose buffers grow once. Later ones take 3
  to 17 ms.
- Once a screen reader listens, the accessibility tree is built in every frame
  again. It could rest while its inputs are unchanged.
- The first toolbar sync, the first address bar key and the first Roster links at
  100,000 pages take 0.1 to 0.6 seconds each.
- Scrolling the Roster takes 9 to 12 ms a step at every size. The cause has not
  been looked for.
- Companion draws the whole window at every refresh, also when nothing moves
  (`wants_frame` in `ports/graphshell/src/web_tree/rest.rs`).
- `canvas-gpu` compiles since `57c312a8` but has not been run since (Finding 6).
- Smaller scans that remain: `src/app/navigation_caption.rs`,
  `src/a11y/project_app_capturing.rs`, `with_graph_pane` in
  `src/app/app_shell_chrome_config.rs`, and the set of arranged pages the toolbar
  builds at every sync.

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
- 2026-12-23: The map is drawn on the graphics card by default, with a switch in
  Settings. A frame that outgrew its buffers is drawn again. A save looks only at
  the pages that changed since the last one. The library tests pass on macOS
  (1,801, with 15 ignored) with Mere `1668ed9b`, Graphshell `65d541eb` and Seiche
  `e63d3ed`.
- 2026-12-23: Sessions are written by a thread of their own, and closing the window
  waits for it. The library tests pass on Linux (1,814, with 15 ignored). On macOS
  one more test failed, only in an optimised build: `offscreen_direction_...` in
  `src/current_page.rs` compared two angles exactly. It now allows the same
  tolerance as the check beside it.
- 2026-12-23: The panes and the toolbar keep their layout between changes, show what
  the pointer is over, and build the accessibility tree only for a reader. A ring
  shows the control that has the keyboard's focus. The library tests pass on macOS
  (1,831, with 15 ignored), each kept layout compared with a fresh one, on Cambium
  `ef962e15` and Genet `a24a99b1`.
- 2026-12-23: A pane that opens, and a window that changes size, are laid out once
  (Finding 15). The library tests pass on macOS (1,844, with 15 ignored) on Cambium
  `2eab57ce` and Genet `a24a99b1`.
- 2026-12-23: The Overview is drawn at 10,000 and 100,000 pages in a window of 2560 by
  1600 pixels (Finding 16), on Netrender `64cc83d9`. Seen in the app on T-PC. The scale
  test times its first drawings.
- 2026-12-24: F6 takes the keyboard round the window's areas, and every button there is in
  the accessibility tree
  ([Turnstone's surfaces in Cambium](2026-07-15_turnstone_surfaces_in_cambium.md)). The
  Open item about it is gone.

- 2026-12-31. Reproduced the missing page write with counters. Both
  the ordinary and profiled Chromium runs passed at the default frame
  count with the earlier first write. Timing targets are unchanged.
