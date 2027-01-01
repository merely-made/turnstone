# Headed scenario receipts

## Personal controls and block panes

Build the default product from `ports/graphshell/web` with the checkout's
usual target. Point `--pkg` at the output of `wasm-bindgen --target web`
(default: `web/pkg`). Use Pillow and websockets 15 or later.

```text
python tests/run-personal-controls.py --chrome <chrome-executable> --out <local-evidence> --pkg <bindings>
```

The runner serves the packaged Turnstone entry on loopback and starts
Chrome with a disposable profile. It drives the Cambium accessibility
mirror's measured coordinates and keyboard input. It also advances the
profile revision in that disposable database to exercise a stale save
and reloads as a follower to check refusal. Keep captures outside git.

### Read and Knot

Use `--joint` with the full [notebook tools package](../../README.md)
under `<bindings>/authoring`. This drives the actual browser editor,
checks the two granted selections and the reviewed edit, tests Undo/Redo,
and verifies IndexedDB changes only on explicit Save. A competing revision
must leave the working text alone. Set `AUTHORING_JOINT_COMPONENT` to the
absolute joint Wasm path to import it in the disconnected editor on that run.
Run `node tests/run-joint-tool.mjs`
separately with `playwright-core`, `CHROME` and `AUTHORING_JOINT_COMPONENT`
set for raw import, offline use and lost-confirmation controls at the
worker/owner callback boundary.

Use the same command with `--reading` for the zoom dial, keyboard and
notebook happy path, and `--reading-failures` for stale source, note
transaction abort, Map-only retry and follower checks. Keep the output
directories distinct. The driver supplies a Markdown file through the
file input, compares the painted page before preview and after release,
and inspects the browser-local note, citation bytes and receipt. The
faults affect only the disposable profile. These runs do not use the
paired desktop editor.

## Shared view device scales

`run-shared-scales.py` is a separate offscreen and headless check. Use a
fresh local evidence directory per run. From the Turnstone workspace,
with the checkout's normal Cargo target, set `SHARED_VIEW_DIR` to the
native output directory and run:

```text
cargo test -p graphshell --lib -- --ignored native_surfaces_at_device_scales
```

From `ports/graphshell/web`, build the browser package in its own workspace:

```text
cargo build -p graphshell-web --target wasm32-unknown-unknown --features remote-cards-receipt
wasm-bindgen --target web --out-dir pkg <target>/wasm32-unknown-unknown/debug/graphshell_web.wasm
python tests/run-shared-scales.py --native <native-dir> --web <web-dir> --chrome <chrome-executable> --product
```

Use Pillow and websockets 15 or later. Either host can run separately.
The native test uses a scale-reporting window, device texture readback and
the AccessKit window transform. Chrome uses device metrics, WebGL2, the
browser accessibility mirror and compositor screenshots. Each check scans
the hit edges at pixel centres, then measures paint colour steps in the
PNG. A swatch's glyph is smaller than its accessible button. Each accepted
sample must reject a target shifted three physical pixels and a target from
the preceding frame, even on a stationary scene. This does not test a
physical screen reader or monitor.

The native run also saves and restores the Map, edits a member and
exercises remote board selection, movement, cancellation, permission
withdrawal and keyboard navigation. At 1x the browser sends pointer and
keyboard input to Map, the swatch and the board, drags and cancels with
touch, and replaces a mounted offer. The hit scan reads the presented
board without injecting gestures during a drag.

`--product` runs the saved edit and reopen scenarios in successive pages
of the same temporary Chrome profile. It also checks camera restoration
after a pan, loading a projection in the inspector and switching between
Compare and Relations in the practice workspace. These scenarios use
the application's scenario runner, separately from the browser inputs.

## Scenario runner

`run-headed-receipt.py` uses the adjacent `receipt_sink.py` by default. The runner keeps its existing browser options, page geometry, capture handling, timeout, and cleanup behavior. Supply its existing required `--web`, `--out`, `--scenario`, `--query`, and `--node` arguments as before.

An optional `--origin http://127.0.0.1:PORT` selects a separate local page gateway. When the selected sink resolves to the tracked `receipt_sink.py`, the runner passes that exact page origin through `--allowed-origin`. The sink admits JSON POSTs and their preflight only on `/scenario-progress` and `/scenario-receipt`, only from that origin. It does not use wildcard origins or credentials. Without a separate gateway, the allowed origin is the sink's own loopback port.

`--sink PATH` retains support for an explicit external sink. If it resolves to another file, the runner keeps the previous sink command arguments and does not pass `--allowed-origin`. A custom sink serving a separate gateway must already provide compatible receipt handling; this runner does not assume it supports the tracked helper's origin option.

For direct helper use:

```bash
python3 receipt_sink.py --web WEB_DIRECTORY --out RECEIPT_DIRECTORY \
  --port 19940 --allowed-origin http://127.0.0.1:19930
```

The receipt parser, progress file, scenario result, decoded captures, and `scenario.done` format are unchanged. This helper only delivers receipts; successful receipt transport does not itself qualify a scenario, GPU, accessibility, or presentation result.


## Browser presentation qualification

Everything the WebGL presentation lane's qualification needs is in this directory: `presentation-webgl-fixture.html` (the actual packaged viewer under test), `run-presentation-webgl.py` (one browser route per run), `compare-presentation-captures.py` (the cross-backend comparator) and `presentation-mount.mjs`. Nothing else has to be copied in.

The fixture has three modes, chosen by the runner's `--mode` (the `?mode=` query):

- `presentation` (default): scenario picking and keyboard actions, three captures (`before-loss`, `after-restore`, `odd-resize`), WebGL2 context loss and restoration when `--force-context-loss` is set, zero-extent suspension and removal/remount. The route under test is `--backend webgl2|webgpu|auto`.
- `compare` (needs the opt-in `webgpu/` comparison build, `build-viewer.py --with-webgpu`): the same sequence with `data-reduced-motion` set so both backends draw the same frame, and the WebGPU route takes the graph-command click that the WebGL2 route makes during context loss, so both reach the same state before each capture. It also records the WebGPU adapter, console warnings and errors, the root's disclosed state, and each capture's extent and last pixel. The last pixel is checked against the background at device scale 1; at any other scale it only has to be opaque. Run WebGL2 with `--force-context-loss` and WebGPU without it. Captures from `presentation` mode on the two backends are not comparable, because the sequences differ.
- `auto-choice`: with `--backend auto`, checks that Auto loads the one WebGL2 artifact (`data-viewer-artifact`) and presents on WebGL2 when a WebGPU device exists. On the Linux machine pass `--angle vulkan` so the device exists; on the Mac it does with no flag.

`run-presentation-webgl.py --web <site> --out <new directory>` serves `<site>` (the fixture as `index.html`, `mount.js`, and `pkg/webgl2/`, plus `pkg/webgpu/` for the comparison modes), launches one browser, writes `result.json`, `summary.json`, the decoded `*.png` captures and `launch.json`, and exits nonzero unless the fixture passes. It requires the browser to be in the runner's own cgroup, so launch it under a memory-capped scope (below). `--device-scale-factor N` passes `--force-device-scale-factor=N` (Chrome only). `--browser firefox` selects Firefox, `--disable-webgpu --backend auto` the fallback, `--angle gl|vulkan|swiftshader` the ANGLE backend (default `vulkan` for `--backend webgpu`, otherwise `gl`), and `--port` the loopback port (default 8975, so run routes one at a time).

### Environment

- macOS: `run-presentation-webgl-macos.py` (same options; the real Google Chrome and Firefox apps, ANGLE on Metal by default, no cgroup assertion; `--angle metal|gl|swiftshader`; `--disable-webgpu` is `--disable-features=WebGPUService`, which leaves the API with no adapter; Firefox runs at `devPixelsPerPx` 1 or the given scale factor). Pass `--headed` and `--device-scale-factor 1` (a Retina default of 2 is not the documented scale), wrap it in `caffeinate -d -i`, and check display sleep and Spaces if a page looks hidden. The comparator needs Pillow.

- Hardware GL routes need the desktop display. From an SSH or bare tty session, set `DISPLAY=:0` and the session's Xauthority, which on this machine is `/run/user/$UID/.mutter-Xwaylandauth.*`; without them ANGLE cannot open a display and the page never becomes ready.
- Vulkan WebGPU needs X11: leave `WAYLAND_DISPLAY` unset (`env -u WAYLAND_DISPLAY`). Chrome is the Flatpak build at `/var/lib/flatpak/app/com.google.Chrome/...`; Firefox is `/usr/bin/firefox`.
- Builds and browsers are heavy. Run each one at a time under `nice` in a memory-capped scope, for example `systemd-run --user --scope --quiet -p MemoryMax=9G -p MemorySwapMax=0 nice -n 19 COMMAND`. The runner asserts that the browser shares its cgroup, so wrap the runner itself, not only the browser.
- Needs `node` (Terser, `presentation-mount.mjs`) and Pillow (the comparator). Keep physical-GPU and SwiftShader results separate.

### Sequence

Run from the repository root. `$OUT` is a new directory outside the tree.

```bash
GUARD='systemd-run --user --scope --quiet -p MemoryMax=9G -p MemorySwapMax=0 nice -n 19'
WEB=ports/graphshell/web
T=$WEB/tests
OUT=$HOME/Code/testing/mere/presentation-$(date +%Y%m%d)
mkdir -p $OUT
export DISPLAY=:0 XAUTHORITY=$(ls /run/user/$UID/.mutter-Xwaylandauth.* | head -n1)
unset WAYLAND_DISPLAY
```

1. Package the viewer artifact (add `--with-webgpu` to also build the comparison `webgpu/`) with the pinned tools: `wasm-bindgen-cli` 0.2.129 (`cargo install wasm-bindgen-cli --version 0.2.129 --locked --root <tools>`) and Terser 5.51.2 (`npm ci --ignore-scripts` in `$WEB/scripts`, then `$WEB/scripts/node_modules/.bin/terser`). The build refuses unless every cap passes (Wasm 3,670,016 B gzip per artifact, glue 20,480, mount 8,192, history 131,072, and the physics Worker module's Wasm 655,360, which is not part of a route's first load); it writes `viewer-delivery.json` beside the artifacts.

   ```bash
   $GUARD python3 $WEB/scripts/build-viewer.py --out-dir $OUT/pkg \
     --wasm-bindgen <tools>/bin/wasm-bindgen --terser $WEB/scripts/node_modules/.bin/terser
   ```

2. Assemble the site once; both modes read the same fixture:

   ```bash
   mkdir $OUT/site && cp $T/presentation-webgl-fixture.html $OUT/site/index.html
   cp $WEB/mount.js $OUT/site/ && ln -s $OUT/pkg $OUT/site/pkg
   ```

3. The routes. Each must print `"result": "pass"` (33 controls on the WebGL2 routes, 3 on the Auto choice, and 27 on the optional WebGPU comparison route):

   ```bash
   run() { name=$1; shift; $GUARD python3 $T/run-presentation-webgl.py --web $OUT/site --out $OUT/$name "$@"; }
   run chrome-webgl2        --backend webgl2 --force-context-loss
   run chrome-auto-nowebgpu --backend auto --disable-webgpu --force-context-loss
   run firefox-webgl2       --browser firefox --backend webgl2 --force-context-loss
   run chrome-swiftshader   --backend webgl2 --angle swiftshader --force-context-loss
   run chrome-webgpu        --backend webgpu   # only with --with-webgpu
   run chrome-auto          --backend auto --angle vulkan --mode auto-choice
   ```

4. Optional, with the `--with-webgpu` build: the same-state comparisons, at device scale 1 and 1.25. `compare-presentation-captures.py` takes the WebGL2 directory, then the WebGPU directory, and exits nonzero unless each of the three captures matches in size and holds the contract: full-frame RGB RMS at most 1.0, maximum RGB delta at most 16, alpha delta 0.

   ```bash
   run n-gl --mode compare --backend webgl2 --force-context-loss
   run n-wg --mode compare --backend webgpu
   python3 $T/compare-presentation-captures.py $OUT/n-gl $OUT/n-wg
   run f-gl --mode compare --backend webgl2 --force-context-loss --device-scale-factor 1.25
   run f-wg --mode compare --backend webgpu --device-scale-factor 1.25
   python3 $T/compare-presentation-captures.py $OUT/f-gl $OUT/f-wg
   ```

Recorded results on the ThinkPad (AMD Radeon Renoir, Mesa RADV), 2026-10-15, from the committed pieces alone: the six routes pass (33 controls on WebGL2, 27 on WebGPU, 3 on the Auto choice); both comparisons pass with alpha 0 and a maximum RGB delta of 11, at RGB RMS 0.252/0.300/0.299 at scale 1 and 0.258/0.332/0.328 at 1.25. Compare-mode console capture shows `missing #scenario-result` errors on every run; the fixture has no such element and the scenario path does not need it.

Recorded results on the Mac (Apple M4, Chrome 156 and Firefox, headed, scale 1; 2026-11-08, `Code/testing/mere/viewer_webgl2_artifact_20261108/`): chrome-webgl2, chrome-auto with no WebGPU adapter, firefox-webgl2 and chrome-swiftshader pass with 33 controls, chrome-webgpu 27, the Auto choice 3. The compare contract holds for before-loss and (at 1.25) odd-resize, and fails the max RGB delta (161, RMS 0.38) on after-restore at both scales and odd-resize at scale 1: 10 pixels in one glyph cell, deterministic, caused by ANGLE's Metal rasteriser (WebGL2 on SwiftShader is within 6 of WebGPU). Two fixture constants had gone stale and were fixed (the expected last pixel, now 16,23,25,255, and the Graph commands button match).

`node ports/graphshell/web/tests/signed-pack.mjs` checks the page's pack reader (`applets/pack.mjs`) against RFC 8949 encodings and a pack Eidetic sealed, with every byte changed in turn.

`node ports/graphshell/web/tests/presentation-mount.mjs` checks policy precedence, invalid choices, removal/remount, a fetch completing after removal, and that every policy loads the one WebGL2 artifact with no WebGPU probe. The viewer accepts `data-render-backend` or overriding `?render_backend=` with `auto`, `webgpu` and `webgl2`; selected backend, context generation and compute availability are disclosed on the element. Explicit `?gpu=on` refuses on WebGL2.

Packaging uses `npm ci --ignore-scripts` in `web/scripts` and the pinned Terser CLI (`--terser <path>`). The viewer ships one artifact, `pkg/webgl2/` (built without the WebGPU route, so without Classic Vello), to every browser; `mount.js` loads it under every policy and only an explicit `?render_backend=webgpu` names the opt-in comparison build `pkg/webgpu/`. The artifact's Wasm and glue are held to the unchanged gzip caps; the loaded artifact is disclosed as `data-viewer-artifact`. See the dated presentation receipts for exact measurements and remaining qualification gates.

## Turnstone workbench

Run `node --test tests/pane-channel.mjs tests/pane-recovery.mjs` from the
web directory. Those tests cover the window handshake, a hidden owner,
replayed input, writer admission, revision checks and cancelled or failed
recovery writes. They cannot tell whether Cambium painted the second view.

For the browser check use a fresh profile on the same origin throughout.
Open `turnstone.html?render_backend=webgl2` in a 1280 × 900 viewport at
device scale 1. Keep the console open for panics.

1. Open Roster, then **Panes → Detach pane**. The original canvas must
   remain 1280 × 900. The second canvas, `canvas[data-turnstone-viewport]`,
   must have the popup's content extent. Check the pane body and the
   accessible controls, not just the connection status.
2. Select **Subgraphs** in the popup. Confirm the session row in the
   rendered body and the accessibility tree. Close the popup. Roster
   must return on Subgraphs. At 390 logical pixels switch to Map and back,
   then widen and compare the restored split with the original.
3. Save an address locally, open its Roster row and choose **Duplicate
   view**. Check two adjacent tabs, one graph row and the same result
   after reload. Detach Read. Resize just the popup. Check that the
   document and both tabs remain there while the original canvas keeps
   its extent. An address alone does not test passage restoration.
4. Refuse the popup and repeat the detach. Confirm a float in the page.
   With popups allowed again, close a clean owner after its first saved
   checkpoint. Take over in the child and confirm the same profile opens.
5. Repeat with the writer suspended before a child click, then closed
   before it can acknowledge. Takeover must not silently drop that input.
   Cancel the recovery picker where supported. Verify the action remains
   pending and that a successful export includes the unconfirmed input.
