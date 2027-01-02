# Large graphs plan receipts

## 2026-12-22 to 23: before

- Source: Turnstone `a67c9903` with Graphshell `d1bb9571`, and
  `src/app/scale_tests.rs` added.
- M4 iMac, 10 cores, 16 GB, release build, 1280 by 800, three links per page. The
  machine was shared, with a load between 10 and 34, so small steps can read up
  to twice their quiet time.
- Milliseconds. "Default" is an ordinary build. "GPU" is a `canvas-gpu` build with
  the GPU node tier on.

| Step | Default 1,000 | GPU 1,000 | Default 10,000 | GPU 10,000 | Default 100,000 | GPU 100,000 |
|---|---|---|---|---|---|---|
| Adopt the graph | 52.3 | 47.8 | 520 | 734 | 7,848 | 5,097 |
| First map frame | 114.4 | 40.6 | 1,183 | 248 | 13,792 | 1,369 |
| Frame at rest | 3.96 | 0.35 | 53.3 | 5.1 | 577 | 47.0 |
| Panning frame | 40.3 | 2.6 | 434.8 | 9.9 | 92,563 (one round) | 43.8 |
| Drawing it | 44.8 | 7.4 | 449.3 | 4.6 | failed | 3.0 |
| Zoomed in, at rest | 3.4 | 0.28 | 38.7 | 4.2 | not reached | 40.1 |
| Zoomed in, panning | 39.1 | 2.5 | 421.3 | 12.4 | not reached | 44.7 |
| Zoomed in, drawing | 24.3 | 10.6 | failed | 11.4 | not reached | 5.5 |

| Step | 1,000 (default run) | 10,000 (GPU run) |
|---|---|---|
| Hit test | 0.036 | 0.45 |
| Toolbar sync | 0.66 | 10.9 |
| Roster, first | 12.3 | 834 |
| Roster, again | 11.9 | 1,111 |
| Snapshot | 237 | 40,559 |
| Accessibility | 0.008 | 0.031 |
| Address bar key | 0.80 | 15.1 |
| First save | 61 | 724 |
| Save | 77 | 1,064 |
| Graph file, KiB | 2,374 | 23,850 |
| Load | 19.4 | 318 |
| Open an address | 4.6 | 67.4 |
| Frame after opening | 73.7 | 356 |

At 100,000 pages the first toolbar sync took 152 ms and the first address bar key
132 ms.

"Failed" means Vello's `render_to_texture` returned an error and the harness
panicked. The frame had outgrown Vello's buffers (the plan's Finding 11).

## After, 2026-12-23

- This plan's changes on Graphshell `804ca5ea`, with the 0.12.2 shaders of
  Finding 8. The same machine, build, window and links.
- The machine was calm: a load of 2 at the start and 6 when the last of the four
  runs began.
- "GPU" is a `canvas-gpu-nodes` build. Both paths ran to the end at every size.
- "Frame after opening" still includes one physics step here (Finding 7).

| Step | Default 1,000 | GPU 1,000 | Default 10,000 | GPU 10,000 | Default 100,000 | GPU 100,000 |
|---|---|---|---|---|---|---|
| Clone the graph | 0.018 | 0.019 | 0.20 | 0.20 | 7.2 | 4.4 |
| Adopt the graph | 9.8 | 3.8 | 20.4 | 19.2 | 355 | 199 |
| First map frame | 20.2 | 7.7 | 7.1 | 8.0 | 33.0 | 31.6 |
| Frame at rest | 0.59 | 0.34 | 3.8 | 0.20 | 63.8 | 3.1 |
| Panning frame | 2.4 | 2.1 | 3.8 | 0.32 | 62.1 | 3.7 |
| Drawing it | 14.1 | 2.3 | 17.2 | 1.5 | 82.1 | 1.6 |
| Zoomed in, at rest | 0.26 | 0.15 | 0.42 | 0.19 | 3.8 | 1.2 |
| Zoomed in, panning | 2.1 | 2.0 | 2.3 | 2.0 | 6.3 | 3.5 |
| Zoomed in, drawing | 6.4 | 1.6 | not counted | 1.9 | not counted | 1.7 |
| Hit test | 0.017 | 0.019 | 0.20 | 0.21 | 2.2 | 2.1 |
| Toolbar sync, first | 11.4 | 1.1 | 4.8 | 4.5 | 266 | 47.1 |
| Toolbar sync | 0.23 | 0.24 | 2.3 | 2.5 | 45.8 | 34.3 |
| Roster, first | 2.0 | 0.81 | 4.6 | 5.0 | 50.6 | 45.1 |
| Roster, again | 0.088 | 0.085 | 0.088 | 0.087 | 0.091 | 0.084 |
| Roster, drawing | 0.24 | 0.24 | 0.25 | 0.24 | 0.26 | 0.24 |
| Roster, scrolling | 9.5 | 9.7 | 9.7 | 9.5 | 12.0 | 9.2 |
| Roster links, first | 7.1 | 5.4 | 25.0 | 23.9 | 666 | 307 |
| Roster links, again | 0.12 | 0.12 | 0.12 | 0.12 | 0.12 | 0.11 |
| Snapshot | 0.33 | 0.32 | 2.6 | 2.6 | 95.1 | 37.7 |
| Accessibility | 0.008 | 0.008 | 0.031 | 0.027 | 3.1 | 0.83 |
| Address bar key, first | 1.7 | 0.93 | 9.5 | 8.9 | 218 | 100 |
| Address bar key | 0.15 | 0.16 | 1.6 | 1.6 | 30.1 | 16.3 |
| Command key | 0.32 | 0.32 | 1.7 | 1.8 | 32.7 | 15.9 |
| First save | 64.4 | 34.1 | 216 | 204 | 5,092 | 2,157 |
| Save | 53.4 | 51.3 | 450 | 488 | 14,244 | 6,988 |
| Graph file, KiB | 2,374 | 2,374 | 23,850 | 23,850 | 239,453 | 239,453 |
| Load | 15.3 | 15.3 | 174 | 199 | 4,115 | 2,665 |
| Open an address | 0.37 | 0.23 | 2.2 | 2.4 | 27.0 | 21.2 |
| Frame after opening | 4.4 | 4.5 | 60.2 | 62.9 | 3,991 | 3,966 |

"Not counted": the zoomed-in drawings at 10,000 and 100,000 pages on the default
path read 8.2 and 3 ms, but those frames were refused (the plan's Finding 11). The
picture at 10,000 was still of the whole map. Drawn until it fits, with a load of 9
to 15, that drawing takes 4.7 ms at 1,000 pages, 5.7 at 3,000 and 5.9 at 10,000.

The whole-map pictures from the two paths look alike at 1,000 and 10,000 pages, and
so do the zoomed-in ones at 1,000.

The switch in the running app: on a Fedora desktop with a Radeon Vega, with 300
pages beside the Settings pane, it was turned off, on and off again, and the map
was dragged after each of the first two. Every change showed at once. No pixel of
the map differed by more than 24 of 255 between the two ways, and the last state
was in the settings file.

## The Vello line counter, 2026-12-23

Default path, the same source built with each version of the shaders, load about
11. Each cell holds the times of two runs, or of one at 100,000 pages.

| Drawing | 0.12.1 | 0.12.2 |
|---|---|---|
| Whole map, 1,000 pages | 31.4, 31.0 | 14.6, 4.6 |
| Whole map, 10,000 | 190, 190 | 17.2, 17.3 |
| Whole map, 100,000 | 1,837 | 69.4 |
| Zoomed in, 1,000 | 21.8, 22.5 | 4.9, 3.5 |
| Zoomed in, 10,000 | 53.3, 53.4 | 6.2, 6.4 |

In the same runs a map frame took 0.6 ms at 1,000 pages, 4.5 to 5.4 at 10,000 and
48 to 57 at 100,000. The pictures of the whole map at 1,000 and 10,000 pages and of
the zoomed-in map at 1,000 are identical, pixel for pixel, with both versions.

## The parts of a save, 2026-12-23

The same M4 iMac, release build, three links per page, in milliseconds, the
fastest of 5 (of 2 at 100,000 pages). "Before" is `590125f6` at a load of 9 to 15
with pages that had no places yet, "after" the change that looks only at edited
pages, at a load of 7 to 21 with every page placed.

| Part | 1,000 before | after | 10,000 before | after | 100,000 before | after |
|---|---|---|---|---|---|---|
| On the live graph, one page edited | 6.5 | 0.20 | 119 | 2.7 | 1,701 | 38 |
| of it web states and the scene | 0.70 | 0.22 | 8.7 | 2.4 | 185 | 33 |
| of it page classes | 5.7 | 0.02 | 110 | 0.24 | 1,504 | 4.9 |
| Whole save | 66 | 51 | 624 | 425 | 15,300 | 8,887 |

A save took the same time on the live graph before, whatever was edited. The rest
of a whole save only writes. Its parts after the change:

| Part | 1,000 | 10,000 | 100,000 |
|---|---|---|---|
| Read the old graph file | 3.3 | 38 | 406 |
| Build the old graph from it | 9.6 | 126 | 2,281 |
| Read and lay over the old facts | 2.8 | 54 | 718 |
| Compare the operations both hold | 3.2 | 73 | 1,662 |
| Write the facts | 5.6 | 28 | 138 |
| Write the graph | 17 | 98 | 1,039 |

The graph file is 2.3, 23 and 234 MB as indented JSON, and 1.7, 17 and 173 without
the indentation.

### Written in the background

The same iMac, release build and links, at a load of 12 to 13, in milliseconds. A
save is the middle of five, each after one page got a new title.

| Step | Thread | 1,000 | 10,000 | 100,000 |
|---|---|---|---|---|
| Prepare a save | interface | 1.4 | 4.8 | 133 |
| Write it | session-save | 25 | 142 | 1,926 |
| Prepare the first save | interface | 16 | 220 | 2,039 |
| Write the first save | session-save | 27 | 136 | 1,722 |
| Load | opening | 25 | 433 | 6,955 |

The harness makes its graph in memory, so its pages have no class facts and its
first save works them out for every page. A session opened from disk has them, and
its first save costs the same as the later ones. Adding many pages at once pays for
the new pages in the same way.

In the app, on T-PC (Fedora, release build):

- `session_saving.scn`: several saves in a row, a second session and back, with all
  five pages there. Then a sixth page is opened and the window is closed at once
  with its own button. `graph.json` held all six.
- `session_saving_reopen.scn` on the same folder: six pages, the last one in front,
  and the other session as it was left.

## Laying out the interface, 2026-12-23

- `scenarios/pane_layout.scn` on a map of 1,000 pages, read by
  `scripts/report_pane_layout.py`.
- Release build of `2ffd4cfd` with this plan's changes, Graphshell `804ca5ea`.
- T-PC: Fedora 45, 8 cores, Radeon Vega, Wayland, a window of 1280 by 800 at
  scale 2.
- Seven runs, with other builds on the machine (load 6 to 15). "Fastest" is the
  quickest of the runs with the usual number of layouts, closest to a quiet
  machine. "Middle" is the median of the last five.
- Milliseconds. "Style" and "Layout" are for one layout in the fastest run.
  "Whole step" adds every layout the step caused. "Layouts" is how many that was.

| Pane | Step | Layouts | Elements | Style | Layout | Whole step, fastest | Whole step, middle |
|---|---|---|---|---|---|---|---|
| Map alone | select another page | 1 | 256 | 28 | 8.1 | 41 | 67 |
| Map alone | resize the window | 2 | 256 | 22 | 4.0 | 59 | 131 |
| Address bar | open | 1 | 248 | 28 | 7.3 | 35 | 64 |
| Address bar | type a letter | 1 | 262 | 34 | 14.6 | 56 | 104 |
| Address bar | move through suggestions | 1 | 262 | 27 | 7.2 | 34 | 78 |
| Address bar | close | 1 | 256 | 26 | 6.7 | 33 | 74 |
| Roster | open | 5 | 280 | 27 | 8.9 | 172 | 392 |
| Roster | scroll rows | 1 | 294 | 26 | 12.1 | 43 | 71 |
| Roster | move the divider | 2 | 294 | 32 | 12.5 | 91 | 208 |
| Roster | show Links | 2 | 357 | 20 | 7.3 | 55 | 130 |
| Roster | show Table | 2 | 291 | 19 | 7.8 | 53 | 122 |
| Roster | show Nodes | 1 | 294 | 39 | 17.8 | 57 | 106 |
| Roster | close | 3 | 256 | 21 | 0.7 | 102 | 189 |
| Inspect | open | 4 | 301 | 32 | 7.9 | 152 | 268 |
| Inspect | select another page | 2 | 287 | 25 | 7.0 | 63 | 157 |
| Inspect | close | 3 | 256 | 18 | 0.8 | 78 | 125 |
| Overview | open | 19 | 1043 | 84 | 34.0 | 2185 | 3375 |
| Overview | drag the map | 5 | 1043 | 84 | 35.3 | 789 | 1048 |
| Overview | select another page | 2.2 | 1043 | 99 | 41.8 | 299 | 299 |
| Overview | close | 2 | 14 | 15 | 0.6 | 30 | 45 |
| Settings | open | 4 | 477 | 28 | 11.2 | 146 | 214 |
| Settings | scroll | 0.2 | 477 | 28 | 13.4 | 8 | 15 |
| Settings | select another page | 1 | 256 | 26 | 6.4 | 33 | 67 |
| Settings | close | 3 | 256 | 15 | 0.6 | 74 | 149 |
| Arrange | open | 4 | 1058 | 33 | 17.0 | 189 | 376 |
| Arrange | select another page | 1 | 256 | 28 | 7.1 | 35 | 74 |
| Arrange | close | 3 | 256 | 14 | 0.6 | 72 | 168 |
| Memory | open | 4 | 256 | 16 | 3.5 | 84 | 194 |
| Memory | select another page | 1 | 256 | 30 | 7.4 | 38 | 78 |
| Memory | close | 3 | 256 | 14 | 0.7 | 70 | 172 |
| Tabs | open | 2 | 264 | 23 | 4.8 | 56 | 123 |
| Tabs | close | 2 | 256 | 23 | 5.1 | 56 | 118 |
| Search | open | 1 | 248 | 27 | 6.8 | 34 | 76 |
| Search | type a letter | 1 | 262 | 29 | 7.9 | 38 | 84 |
| Search | close | 1 | 256 | 31 | 8.2 | 40 | 82 |
| Three together | open | 13 | 545 | 24 | 10.0 | 484 | 900 |
| Three together | resize the window | 3.8 | 480 | 60 | 23.1 | 304 | 348 |

These steps laid nothing out: leaving the map alone, moving the pointer over the
map or a pane, dragging the map alone or beside the Roster, and turning the wheel
over Inspect or Arrange. The interface's paint list took 0.6 to 0.8 ms a frame in
the fastest runs. Its accessibility tree took 4 to 6 ms in every frame, also when
nothing was laid out, and 10 with the Overview open.

With the Overview open and nothing touched for 12 frames, four of the seven runs
laid nothing out. In the other three the pages were still settling, and it was
laid out 3, 6 and 8 times.

Two steps are missing from this table: selecting another page beside the Roster, and
with three panes open. The script asked for them while the Roster had the focus, and
nothing was selected.

### The Overview drawn as one picture

- The same script, map, machine and window. Release build of `2b3e3fc7` with the
  new Overview, Graphshell `196cff09`, Cambium `b28f4c6a`.
- Three runs, load 4 to 16. The fastest of them, in milliseconds.

| Step | Layouts | Elements | Style | Layout | Whole step | Before |
|---|---|---|---|---|---|---|
| open | 3 | 107 | 13 | 4.2 | 50 | 2185 |
| drag the map | 0.2 | 107 | 16 | 3.3 | 4 | 789 |
| select another page | 2 | 256 | 22 | 5.2 | 55 | 299 |
| close | 2 | 14 | 13 | 0.6 | 28 | 30 |

At rest nothing was laid out in any of the three. The accessibility tree took
about 5 ms a frame with the Overview open, the same as with other panes. The other
panes cost what they did in the table above.

### Layouts kept between changes

- The same map, machine and window. The script was corrected first: it fits the map
  with `act id:view:fit`, drags it back to where it was, and clicks the map before it
  selects a page beside the Roster.
- "Before" is `1eace8d1`, "after" the same with this plan's changes to layout.
- Four runs of each, in turns, load 4 to 8. Every run ended with `RESULT ok`.
- Style and layout for one step, in milliseconds, in the fastest of the four.

| Pane | Step | Layouts | Elements | Before | After |
|---|---|---|---|---|---|
| Map alone | select another page | 1 | 256 | 33.2 | 4.7 |
| Map alone | resize the window | 2 | 256 | 41.1 | 23.1 |
| Address bar | open | 1 | 248 | 31.1 | 3.6 |
| Address bar | type a letter | 1 | 262 | 39.5 | 6.0 |
| Address bar | move through suggestions | 1 | 262 | 32.0 | 3.4 |
| Address bar | close | 1 | 256 | 31.6 | 4.9 |
| Roster | open | 5 | 280 | 140.5 | 55.8 |
| Roster | scroll rows | 1.2 | 294 | 37.4 | 8.5 |
| Roster | select another page | 1 | 256 | 33.7 | 5.0 |
| Roster | move the divider | 2 | 294 | 74.3 | 55.0 |
| Roster | show Links | 2 | 357 | 53.0 | 44.0 |
| Roster | show Table | 2 | 291 | 51.3 | 38.6 |
| Roster | show Nodes | 1 | 294 | 33.7 | 33.6 |
| Roster | close | 3 | 256 | 66.7 | 13.7 |
| Inspect | open | 4 | 284 | 111.8 | 46.4 |
| Inspect | select another page | 2 | 290 | 60.5 | 14.7 |
| Inspect | close | 3 | 256 | 67.3 | 13.3 |
| Overview | open | 3 | 107 | 45.1 | 26.9 |
| Overview | select another page | 2 | 256 | 56.4 | 11.6 |
| Overview | close | 2 | 14 | 25.6 | 6.7 |
| Settings | open | 4 | 485 | 142.0 | 90.9 |
| Settings | scroll | 0.2 | 485 | 8.8 | 0.5 |
| Settings | select another page | 1 | 256 | 37.4 | 4.7 |
| Settings | close | 3 | 256 | 75.5 | 18.6 |
| Arrange | open | 4 | 1058 | 210.3 | 177.0 |
| Arrange | select another page | 1 | 256 | 38.6 | 4.3 |
| Arrange | close | 3 | 256 | 68.1 | 26.1 |
| Memory | open | 4 | 256 | 77.9 | 16.8 |
| Memory | select another page | 1 | 256 | 37.8 | 4.4 |
| Memory | close | 3 | 256 | 66.9 | 9.0 |
| Tabs | open | 2 | 264 | 56.5 | 7.6 |
| Tabs | close | 2 | 256 | 58.5 | 6.8 |
| Search | open | 1 | 248 | 35.1 | 4.9 |
| Search | type a letter | 1 | 262 | 36.9 | 3.9 |
| Search | close | 1 | 256 | 38.8 | 6.3 |
| Three together | open | 13 | 548 | 435.7 | 253.7 |
| Three together | resize the window | 3 | 488 | 125.8 | 93.4 |

The accessibility tree took 3.3 to 8.5 ms a frame before and nothing after, because
nothing read it. The paint list took 0.6 to 1.0 ms a frame in both. Moving the
pointer laid nothing out in either.

### Panes laid out once

- The same script, map, machine and window. "Before" is `847faf39`, "after" the same
  with panes that join the window's layout when they are created and fill their tiles
  in percent.
- Four runs of each, in turns, load 2 to 14. Every run ended with `RESULT ok`. The
  numbers are from the fastest of the four, in milliseconds.
- "Slowest frame" is all of the work the interface thread did for the longest frame of
  the step. The columns before it count style and layout only, for the whole step.

| Pane | Step | Layouts, before | After | Style and layout, before | After | Slowest frame, before | After |
|---|---|---|---|---|---|---|---|
| Roster | open | 5 | 4 | 52.3 | 36.6 | 111 | 64 |
| Roster | move the divider | 2 | 2 | 43.0 | 40.1 | 54 | 56 |
| Inspect | open | 4 | 3 | 40.3 | 26.8 | 118 | 61 |
| Settings | open | 4 | 3 | 75.6 | 51.4 | 158 | 92 |
| Arrange | open | 4 | 3 | 147.6 | 111.2 | 227 | 156 |
| Memory | open | 4 | 3 | 12.0 | 11.8 | 57 | 35 |
| Three together | open | 13 | 10 | 225.5 | 163.5 | 144 | 81 |
| Three together | resize the window | 3 | 2 | 73.6 | 65.0 | 69 | 53 |

The other steps have as many layouts as before and differ by no more than the runs
do among themselves. `src/outer_frame/inline_pane_tests.rs` opens twelve kinds of
pane and resizes each one twice, counts the layouts, and checks that the pane covers
its tile.

### The Overview's first drawing

- T-PC (Radeon Vega, RADV), release build, a window of 2560 by 1600 device pixels.
  "Before" is `9c3d559c` with Netrender `903d0baa`, "after" is `e2a34a14` with Netrender
  `64cc83d9`. Besides the renderer they differ by two commits, about certificates and
  about data in pages.
- The renderer's time for the first drawing after the Overview opened, in
  milliseconds. At 1,000 pages there were six runs of each, in turns, load 3 to 7. At
  the larger sizes there was one.

| Pages | Before | After |
|---|---|---|
| 1,000 | 125, 128, 496, 996, 1162, 1346 | 3.2, 3.7, 4.7, 5.0, 6.5, 50.2 |
| 1,000, opened again | 11 to 23 | 2.8 to 6.5 |
| 10,000 | refused: 23,896,706 lines, the limit is 16,777,216 | 126.9, of which Vello 117.5 |
| 100,000 | not run | 142.9, of which Vello 104.4 |

In the refused run the window kept showing the map without the Overview, and the run
could not take a picture. After the change every run ended with `RESULT ok`, and the
pictures at 10,000 and 100,000 pages show dots, links and a ring around the selected
page.

The pane script, two runs of each in turns, load 3 to 7: the slowest frame while the
Overview opens took 125 and 158 ms before, and 54 and 93 after.

### What is under the pointer

- One question to a pane, old search against new. Release build on the M4 iMac, load
  about 20. Both gave the same answer at every point tried.

| Elements | Before | After |
|---|---|---|
| 242 | 2.25 | 0.31 |
| 1,002 | 46.7 | 1.27 |
| 4,002 | 1,056 | 6.58 |

### A screen reader that arrives late

- T-PC, a desktop without a screen, a message bus and an accessibility bus of its
  own, a map of 40 pages.
- Until something listened, the tree was built 0 times in 340 updates. After
  `org.a11y.Status` was switched on, every update built it.
- A client of AT-SPI then listed 36 controls with the map alone, and 157 once
  Settings had opened.

## Companion at 500 pages, 2026-12-23

- 500 pages with icons, 1,000 linked pairs and 10,000 visits. Panning, zooming,
  dragging and saving visits for 600 frames.
- Chrome 159 on the M4 iMac, WebGPU, a canvas of 2688 by 1652 pixels.
- "Old" is the extension's own package of 07:02 that day. "New map" takes
  Graphshell `804ca5ea`. "Line counter" adds the 0.12.2 shaders. "Checkpoint"
  adds Finding 10.
- Milliseconds. "Missed" is the share of 60 Hz refreshes without a new frame.

| Run | Load before | Frame, middle | 95% | 99% | Longest | Input to screen, 95% | Missed |
|---|---|---|---|---|---|---|---|
| Old | 1.4 | 41.5 | 51.0 | 58.3 | 196 | 124 | 60% |
| New map | 3.1 | 31.7 | 46.5 | 51.5 | 189 | 109 | 56% |
| Old, line counter | 4.3 | 17.1 | 27.1 | 34.5 | 132 | 49.2 | 9.4% |
| New map, line counter | 3.8 | 16.7 | 17.6 | 19.1 | 154 | 48.4 | 1.6% |
| Old | 6.6 | 30.9 | 45.2 | 51.1 | 182 | 105 | 53% |
| New map, line counter | 4.3 | 16.7 | 17.9 | 18.6 | 169 | 39.0 | 2.0% |

The checkpoint runs came later, while other work started on the machine:

| Run | Load after | Frame, middle | 95% | 99% | Longest | Input to screen, 95% | Missed |
|---|---|---|---|---|---|---|---|
| New map, line counter | 6.7 | 16.7 | 21.9 | 36.7 | 107 | 64.9 | 5.4% |
| The same, checkpoint | 18.1 | 16.7 | 19.7 | 27.1 | 40.9 | 47.9 | 1.6% |
| New map, line counter | 21 | 16.7 | 22.7 | 60.1 | 469 | 66.7 | 10.7% |
| The same, checkpoint | 21.7 | 16.7 | 20.8 | 32.3 | 58.7 | 50.6 | 3.7% |

A profile of the package before the checkpoint change put its longest stretch at
233 ms: 182 in the checkpoint and 23 in a map frame that followed. The second
longest, 168 ms, was the first save after opening, which read every waiting visit.

## Companion at 500 pages on O-PC, 2026-12-31

Turnstone `e4c3953dc078`, Chromium package built from the release Wasm
modules, Chrome 159.0.8154.113, WebGPU, 2662 by 1370 canvas at 2x.
Ryzen 9 7940HS, 16 logical CPUs, 31 GiB visible memory. The desktop
session used a new browser profile per run. Build counts were zero before
launch and throughout one-second sampling. The page and visit counts
match the iMac run. The current script asks for 900 frames by default.
The older table used 600.

| Requested frames | Median ms | 95% ms | 99% ms | Longest ms | Input to visible 95% ms | Missed at 60 Hz | Result |
|---|---|---|---|---|---|---|---|
| 900 | 7.3 | 11.9 | 15.1 | 27.4 | 33.1 | 1/902 | Fail, no page write |
| 900 with active CPU profile | 7.2 | 11.2 | 15.1 | 24.3 | 30.8 | 0/901 | Fail, no page write |
| 1800 | 7.7 | 12.3 | 15.1 | 46.0 | 32.0 | 4/1805 | Pass |

All three met the script's four timing targets, including the 1.1 and 2
refresh limits, less than 1% missed at 60 Hz, and 50 ms for input. The
detected refresh period was about 6.06 ms. At that cadence the missed
shares were 14.35%, 11.06% and 16.35%.

`qualify-pacing.mjs` schedules the first page write on interaction step 60.
Both default-length runs recorded one drag and one open and finished with
an empty `pages_ms` and no live error. The built-in scenario reported ok.
The qualification requires a completed write too. Changing only
`PACING_FRAMES` to 1800 gave two drags, two opens and one write in 1790 ms.
The default workload remains unqualified.

The CPU profile sampled the Wasm frame callback and WebGPU buffer writes
and submissions. The slowest measured DOM frame stage took 9.9 ms,
mutation 3.7 ms and faces 1.4 ms. The CPU frame maximum was 22.0 ms and
the GPU maximum 24.838 ms. These maxima have separate clocks and the
receipt does not correlate them to one frame. The raw receipts, active
profile and build counts are under
`Code/testing/turnstone/browser-standards-1228/current/companion1/` on O-PC
in `run1`, `profile1` and `extended` and their adjacent logs.

## Companion at 900 frames on O-PC, 2026-12-31

Turnstone `8a05b8a4`. The web source was unchanged from the Chromium
package built at `e4c3953dc078`. Same package, signed-in desktop and fresh
profiles. All samples had zero builds in the one-second counts. The
control only recorded the interaction times. Step 44 began at 10,521 ms
and was the last. Step 60 requires at least 11,800 ms of waiting alone.
The write was never issued. In both changed runs it began at step 20.
The driver still waits for it to complete and requires a drag and an open.

| Run | Steps | Write ms | Interval p95 ms | Interval p99 ms | Input p95 ms | Missed at 60 Hz | Result |
|---|---|---|---|---|---|---|---|
| Control | 44 | None | 12.9 | 17.1 | 42.8 | 2/903 | Fail |
| Earlier first write | 47 | 1373 | 14.4 | 18.8 | 42.7 | 5/906 | Pass |
| Earlier with active CPU profile | 48 | 701 | 14.5 | 19.2 | 40.7 | 6/907 | Pass |

Each run logged one drag and one open. All four timing checks passed in
all three runs. The longest changed intervals were 63.1 and 59.4 ms.
Raw receipts, images, build counts and profile are under the preceding
O-PC path in control900, shift900 and profile900. The T-PC copies of
the receipts are in Code/testing/genet/window-followup-1231.
