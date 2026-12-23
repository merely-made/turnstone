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
panicked. The cause is not known. The app draws through another call that
reports the error as `Failure::Raster`; whether the app survives it was not
checked.

## After, 2026-12-23

- `6abb43d6` with this plan's changes, Graphshell `804ca5ea`, the same machine,
  build, window and links.
- The machine had a load between 58 and 73, so these numbers are pessimistic. A
  calmer run is wanted before the done-conditions are called.
- "GPU" is a `canvas-gpu-nodes` build. Both paths ran to the end at every size.
- "Frame after opening" still includes one physics step here (Finding 7).

| Step | Default 1,000 | GPU 1,000 | Default 10,000 | GPU 10,000 | Default 100,000 | GPU 100,000 |
|---|---|---|---|---|---|---|
| Clone the graph | 0.021 | 0.022 | 0.75 | 0.26 | 7.7 | 9.6 |
| Adopt the graph | 12.0 | 4.7 | 24.7 | 29.8 | 579 | 414 |
| First map frame | 23.4 | 16.9 | 10.8 | 16.6 | 49.4 | 72.5 |
| Frame at rest | 0.70 | 0.42 | 6.7 | 0.23 | 96.2 | 8.9 |
| Panning frame | 2.8 | 3.8 | 10.7 | 0.48 | 123 | 9.2 |
| Drawing it, Vello shaders 0.12.1 | 31.7 | 19.9 | 193 | 2.9 | 1,732 | 2.7 |
| Zoomed in, at rest | 0.32 | 0.18 | 0.56 | 0.22 | 3.9 | 1.8 |
| Zoomed in, panning | 2.5 | 2.5 | 2.8 | 3.5 | 6.2 | 7.8 |
| Zoomed in, drawing | 23.3 | 10.3 | 55.0 | 11.9 | not counted | 12.1 |
| Hit test | 0.021 | 0.022 | 0.25 | 0.26 | 2.6 | 2.9 |
| Toolbar sync, first | 15.8 | 1.0 | 16.7 | 9.2 | 340 | 83.4 |
| Toolbar sync | 0.27 | 0.25 | 5.4 | 4.6 | 81.4 | 84.3 |
| Roster, first | 2.6 | 0.86 | 6.2 | 5.3 | 87.1 | 99.7 |
| Roster, again | 0.09 | 0.10 | 0.10 | 0.09 | 0.11 | 0.19 |
| Roster, drawing | 0.28 | 0.87 | 0.78 | 0.26 | 1.2 | 0.29 |
| Roster, scrolling | 11.5 | 13.4 | 12.6 | 11.6 | 17.1 | 18.7 |
| Roster links, first | 9.8 | 6.7 | 59.7 | 32.5 | 565 | 582 |
| Roster links, again | 0.14 | 0.13 | 0.14 | 0.27 | 0.14 | 0.27 |
| Snapshot | 0.41 | 0.35 | 3.5 | 3.3 | 78.6 | 92.5 |
| Accessibility | 0.009 | 0.009 | 0.041 | 0.041 | 1.2 | 3.1 |
| Address bar key, first | 3.4 | 1.1 | 12.0 | 10.8 | 340 | 195 |
| Address bar key | 0.19 | 0.18 | 1.9 | 2.0 | 23.2 | 30.2 |
| Command key | 0.37 | 0.36 | 3.7 | 2.1 | 28.6 | 32.1 |
| First save | 61.1 | 51.9 | 381 | 255 | 5,051 | 4,221 |
| Save | 75.9 | 78.7 | 834 | 741 | 13,264 | 13,261 |
| Graph file, KiB | 2,374 | 2,374 | 23,850 | 23,850 | 239,453 | 239,453 |
| Load | 28.1 | 18.4 | 333 | 355 | 5,489 | 5,605 |
| Open an address | 0.26 | 0.29 | 4.7 | 6.7 | 43.0 | 46.8 |
| Frame after opening | 5.4 | 6.0 | 106 | 115 | 6,953 | 6,477 |

"Not counted": the zoomed-in drawing at 100,000 pages on the default path read
5 ms and may be of a frame that was refused. The harness kept only the picture of
the first drawing, which at 10,000 pages was of the frame before the zoom. Both
are fixed in the harness.

The whole-map pictures from the two paths now look alike at both sizes, and so do
the zoomed-in ones at 1,000 pages. Zoomed in at 10,000 pages, the GPU picture is
right and the default one was the wrong frame.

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
