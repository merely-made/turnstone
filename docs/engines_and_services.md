# Engines and services

## Services

`cargo run --release --features audio,authoring` composes those two services;
`full-services` admits all eight services. Foreign browser engines, NomadNet,
Piccolo control scripts and the Wasm participant host each require their own feature.
The default desktop mod and command-pack hosts use Wasmtime. Invited graphs use
`graphshell-host/coop`, which enables `custody-client`, `native` and
`webrtc-join`. Turnstone's Places and private sharing workers require `peers`.
Identity unlock, session configuration and unused-service teardown do not start the audio or
peer workers. Pure document, retention, custody and saved-pane contracts stay
available in the default build. Knot's blob evidence store currently uses its
supplier's `peers` feature; `authoring` admits that assembly without installing
Turnstone's peer workers. Distillery currently shares its installed mesh
assembly and inference wire vocabulary in one supplier crate; selecting
`inference` admits that dependency assembly, but does not start Turnstone's
place or sharing workers.

## Scripted Genet engines

Build the native app with `cargo build -p turnstone --features scripted-webgl`
to enable Genet's scripted HTML routes. In the Inspector, open **Change viewer**
and choose **Genet (Bole)** or **Genet (Vano)** to switch the selected page's engine.
The choice is saved per page, and switching a live page reloads it in the chosen engine.
Vano requires a 64-bit target. `TURNSTONE_GENET_ENGINE=bole` or
`TURNSTONE_GENET_ENGINE=vano` sets the default for pages using Auto.
The WebGL backdrop regression can be run on Windows with
`scenarios/run_native_webgl_backdrop.ps1 -Executable <turnstone.exe> -ArtifactDir <fresh-directory> -Engine bole`.
Run it again with `-Engine vano` and another fresh artifact directory to compare engines.
Add `-SwitchEngines` to start with the other engine and switch the live page through
the Inspector before checking its pixels. It serves the fixture from loopback,
selects engines through the picker and samples the composited Turnstone window.

## NomadNet and place routes

NomadNet pages over Reticulum are optional: `cargo run --features nomadnet`
links Retinue, whose terms bar uses contributing to model training, so no default
build carries it. Without the feature a `destinationhex:/path` address still
parses and the Micron projection still renders saved source, and a page request
answers with a typed refusal. `scripts/check_default_links.py` keeps the default
free of Reticulum engines.

The optional `place-reticulum` feature enables Commons graph catch-up for two
already enrolled place members with current group keys. In each place's session
directory, save a `place-reticulum-graph.json` containing the shared `container`
ID, a `route` (`{"listen":"IP:PORT"}` or `{"dial":"IP:PORT"}`), and the other
member's signed `peer` contact from `ReticulumGraphContact::for_graph`. The
optional `poll_ms` defaults to 2000 and accepts 250 to 60000. Use **Reconnect
place** to activate the saved route. The dialer starts catch-up rounds after
reconnect and after its own edits. The listener's edits travel on the next poll.
This route uses Reticulum/TCP with Noise and carries the encrypted graph lane.

## System webview

The local Windows system-webview implementation is optional:
`cargo run --features scry`. It requires the WebView2 runtime and a D3D12 host;
construction failures are reported by the browser. Two-page native qualification
records cookie retention and current captured pixels in the
supplier integration receipt (`Code/testing/turnstone/receipts/browser_supplier_integration_20261006/README.md`).

Knot and Redshank share the Mere/Genet surface family with Turnstone, so
retained-surface, publishing and projection interfaces have one source identity.
The current-family receipt (`Code/testing/turnstone/receipts/browser_family_20261007/README.md`)
records the Servo 0.7 and CEF `154.5.0+154.0.34` browser suppliers.

## Browser supplier status

Current browser work follows the
[user-agent taxonomy](../design_docs/2026-11-02_user_agent_taxonomy_plan.md):
registry-derived engine choices and optional Windows Scry, Weld and
Servo/Graft hosts on the existing wgpu device. Scry and Weld use per-node
profiles; Servo shares one explicitly named, configurable process profile
across its views. The integration receipt (`Code/testing/turnstone/receipts/browser_supplier_integration_20261006/README.md`)
records scoped Scry/Weld input, persistence, permission and teardown controls,
and mixed-runtime pixels. Servo's default reopen can still produce a white
frame. Those captures qualify their recorded binaries; the upstream repin
requires fresh native checks. Current-family resize probes also expose stale
Servo pixels after the page has received its new viewport. Explicit GPU
completion diagnostics have positive and negative controls; reliable default
ordering remains a Graft release gate. Foreign accessibility, OS IME, lenses and
native rehosting remain separate gates.

The portable source includes two published Mozilla private ICU packages with
three dependency ranges widened; their Rust, data and license bytes are
preserved. An exact official ICU CAPI release source isolates its FFI-facing
2.1 family from Genet's newer Rust ICU family. Provenance, resolver controls
and seven page-native Intl/normalization probes are in the current receipt.

The local October engine-picker patch derives choices from actual registries,
uses human labels, and keeps unavailable saved pins visible with reasons. Its
qualification receipt (`Code/testing/turnstone/receipts/browser_engine_inventory_20261005/README.md`)
records default/optional-Weld tests and the native picker scenario.

## Graphshell endpoint

Turnstone exposes its first local Graphshell projection through the library's
`remote_projection` adapter. Mere cartography maps the live graph into a
sceno spiral and routed relations; Graphshell resolves separately
transferred cards and returns advertised intents through Servitor. The G3
receipt and exact acceptance boundary are recorded in
`docs/2026-07-22_g3_graphshell_endpoint_receipt.md`.
