# turnstone

Turnstone is an experimental local-first web browser that maps pages, notes,
conversations, shared places, and small-web resources into one persistent
graph rather than a row of tabs. HTTP, Gemini, Gopher, Spartan, Scroll, and
NomadNet sit beside local documents and peer exchange inside the same canvas
and tiled Workbench.

Turnstone is the browser project the rest of the Merely stack grew out of:
[Mere](https://github.com/merely-made/mere) holds the linked-data graph,
[Graphshell](https://github.com/merely-made/graphshell) and
[Cambium](https://github.com/merely-made/cambium) supply the host runtime and
GUI toolkit, [Scenograph](https://github.com/merely-made/scenograph) and
[Seiche](https://github.com/merely-made/seiche) drive scenes and spatial
layout, [Inker](https://github.com/merely-made/inker) and
[Genet](https://github.com/merely-made/genet) lay out and paint documents,
[Murm](https://github.com/merely-made/murm) and
[Gemot](https://github.com/merely-made/gemot) carry peer places, and
[Knot Editor](https://github.com/merely-made/knot-editor) owns authored
documents.

<p align="center">
  <img src="assets/screenshots/tour.gif" alt="A nine-step tour of Turnstone: sample meres on the graph canvas, typing an address, the page joining the graph as a linked node, the page opened in the Workbench, a Gemini capsule and a Gopher menu tiled beside it, the Inspector, the Trail, and the command palette" width="900"><br>
  <sub>A short tour: type an address, watch the page join the graph, then read web, Gemini and Gopher side by side.</sub>
</p>

## Status

Experimental reference browser host; active plans and open gates live in
[`design_docs/DOC_README.md`](design_docs/DOC_README.md).

- **Working today:** graph canvas (pan, zoom, isometric view, layout
  strategies); omnibar (find, go, actions); native `genet.livery`, Reader, and
  smolweb document lanes plus optional hosted browser engines (`scripted-webgl`,
  `weld`, `scry`, `servo`) with per-origin and per-page selection; retargeting
  Roster, Trail, Gloss, Overview, and Inspector panes; platen-tiled Workbench
  with multi-window tear-out; multi-session switching and restore; and invited
  Places composing Personae, Gemot, and live Knot document projections.
- **Workspace packages:** root `turnstone` binary, `turnstone-ontology`,
  `graphshell-mcp`, `ports/graphshell` (`graphshell`, `graphshell-blocks`,
  `graphshell-web`), `ports/pelt`, `ports/smolweb-pack`, `ports/tabard/desktop`,
  and `sandbox_bootstrap_win`.

## Build and run

Windows builds need the MSVC C++ build tools, Windows SDK, CMake, and Ninja.
Family dependencies resolve from git on `main`; `Cargo.lock` is untracked and
recorded per commit as a git note (`house resolved show <commit>`).

```sh
cargo run     # launch Turnstone with native Genet and smolweb lanes
cargo test    # unit tests
```

Optional browser/script engines and resident services are feature-selected at
build time (`full-services` enables all eight services without enabling foreign
browser engines):

| Engine feature | Adds | Service feature | Admits on first demand |
| --- | --- | --- | --- |
| `scripted-webgl` | Genet JS (Bole or Vano) + WebGL | `audio` | Redshank playback and the Hocket recorder on one output |
| `weld` | Off-screen CEF / Chromium (`CEF_PATH`) | `authoring` | Knot local/resident document engine |
| `scry` | System webview (WebView2 on Windows) | `peers` | Places and private document sharing (`+ authoring`) |
| `servo` | Upstream Servo via Graft (`scripts/build_servo_windows.py`) | `inference` | Resident answer client and Distillery surface |
| `nomadnet` | NomadNet over Reticulum via Retinue | `workshop` | Athanor workshop surface and worker |
| `wasm` | Wasmtime participant host | `sky` | Analytical Sky pane (`cleromancy-sky`) |
| `lua` | Didgeridoo Lua control scripts | `diagnostics`, `endpoint-process` | Device-receipt pane; subprocess endpoint adapter |

With `--features audio`, choose **Open Hocket** from the command palette.
Open a `.hock` project, or arm a track, choose **Basic drums** and click
**Add drum loop to armed track**. Start a Redshank episode alongside it.
Turnstone shares the output and keeps the two transports independent.
Save the project to a file to keep your changes. The workspace remembers
the pane. If Hocket asks you to save or discard changes, make your choice
and close the pane again. Microphone recording is unavailable in this host.

Run local source-size and dependency boundary checks with
`python scripts/check_boundaries.py` and `prek run --all-files`.

## Screenshots

<p align="center">
  <img src="assets/screenshots/canvas.png" alt="Turnstone's graph canvas holding three sample meres, alpha, beta and gamma, with their documents drawn as pictograph tiles under the Cambium chrome" width="900"><br>
  <sub>Three sample meres on the graph canvas.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/overview.png" alt="Turnstone graph canvas beside its Overview pane, a minimap of the whole graph with the focused node ringed" width="900"><br>
  <sub>The Overview pane beside the focused canvas node.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/workbench-split.png" alt="Turnstone Workbench with three tiles side by side: the merelyllc.com home page, the Project Gemini capsule and the Floodgap Gopher menu, each in its own palette" width="900"><br>
  <sub>A web page, a Gemini capsule, and a Gopher menu tiled side by side in the Workbench.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/inspector.png" alt="Turnstone Inspector pane beside three Workbench tiles, listing the focused Gopher node's title, address, viewer and engine" width="900"><br>
  <sub>The Inspector following the active Workbench tile.</sub>
</p>

Reproduce offline screenshots with `scenarios/readme_screenshots.scn` and live
network screenshots with `scenarios/readme_live_screenshots.scn` via
`TURNSTONE_SCENARIO`, a fresh `TURNSTONE_ROOT`, and `TURNSTONE_CAPTURE_DIR`.

## Guides

- [Navigation, hosted engines, and settings](docs/navigation_and_settings.md):
  per-site engines, Windows Servo/CEF staging, toolbar controls, theme rules,
  and environment variables.
- [Engines and services](docs/engines_and_services.md): optional engine/service
  requirements, NomadNet and Place routes, and supplier status.
- [Practising with Woodshed](docs/practice_handoff.md), [Retained answers](docs/retained_answers.md),
  [Discovered sites](docs/discovered_sites.md), and [Ontology packs](docs/ontology_packs.md).
- [Development](docs/development.md) and [`design_docs/DOC_README.md`](design_docs/DOC_README.md).

## License

MPL-2.0 ([`LICENSE`](LICENSE)).

---

*This readme is periodically refreshed with an automated workflow. I edit as needed but take it with a grain of salt!*
