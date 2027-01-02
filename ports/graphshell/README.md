# graphshell (port)

The reference application over [`crates/graphshell`](../../crates/graphshell).
The stack crates carry sessions; this port decides who gets one, runs the serve
loops, hosts resident endpoints, and renders projections.

Package name `graphshell`. Embedders depend directly on `chirograph` for the
protocol, `graphshell-client` for client state, and `graphshell-endpoint` for
serving projections, all three in the
[Graphshell repository](https://github.com/merely-made/graphshell), the protocol
layer below Mere. These capabilities do not require the reference port.

The native opt-in `moot-resources` module composes the existing Moot resource
view with verified retained Graphshell session authority and current Gemot and
Eidetic owners. A mount holds independent inspection, pending feedback and
opened bytes. The embedding host supplies current revocations, its clock,
signer and stores, and schedules the asynchronous operation pump after input
or explicit refresh. Rebuilding the view performs no domain operation.

The finite `moot-resource-proof` binary mounts two readings on the shared
Cambium native host. Run `cargo run --locked -p graphshell --no-default-features
--features moot-resource-proof --bin moot-resource-host`; pass
`-- --receipt DIRECTORY --size 1280x920` to execute the bounded native proof
and close its window. Wide and compact native cases each passed four presented
owner-state captures; these qualify paint/layout, not physical input or themes.
Its public, unsealed
in-memory fixtures use verified sans-I/O admission, with supplied carrier facts;
they qualify no live peer, persistent community or private custody. Actual app
session/coop routing remains open. The [Moot host plan](https://github.com/merely-made/gemot/blob/main/design_docs/archive_docs/2026-11-01/2026-06-12_moot_object_m1_plan.md#admitted-graphshell-resource-mount-2026-10-12)
and [qualification record](docs/receipts/moot_resources_host_20261012/qualification.json)
retain the acceptance scope.

The `personae-vault` binary is djinn's terminal custody client. From Mere, run
`cargo run -p graphshell --bin personae-vault -- --help`. It accepts a broker
endpoint and persona name; djinn owns the vault path, unlock gate and private
command execution. With djinn absent or Locked, commands needing identity
stay pending. The public `profiles` roster remains readable while Locked.

Turnstone hosts the resident graph and its native co-op controls. Open
`mere://resident/DOMAIN`, choose a live session, then choose **Co-op** and
**Use this graph for co-op**. The guest opens the invitation in Turnstone’s
**Invited graph** pane. The resident host and journal own the graph, and
guest edits retain admitted authorship. The [native harness](../../support/graphshell-coop/README.md)
records the current contact and invitation commands and verifies scope,
revocation and cold reopen. The standalone viewer’s historical receipts
remain available:

| Boundary | Receipt |
| --- | --- |
| Intel Mac owner and M4 Mac guest, direct LAN and cold reopen | [Mac-to-Mac](docs/receipts/coop_two_machines_20261020/README.md) |
| Mac owner and physical Fedora ThinkPad guest, Radeon/Wayland and cold reopen | [Mac-to-ThinkPad](docs/receipts/coop_mac_thinkpad_20261020/README.md) |
| Forced relay carriage, scope, attribution, revocation and cold reopen | [Relay](docs/receipts/coop_relay_20261020/README.md) |
| Relay loss during save, explicit reconnect/retry, revocation and cold reopen | [Current recovery](docs/receipts/coop_recovery_20261024/README.md) |

To select relays, add `"coop_relay_urls": ["https://relay.example/"]` to the
owner's existing Djinn profile settings and restart Djinn. An empty or absent
list keeps co-op LAN-only. An unreachable configured relay fails contact
creation. Reachability does not change invitation or graph authority.

## Modules

The serving half these compose (admission and its action check, the accept
path, the line codec, `SessionAuthority` and `AdmittedEndpointContext`, the
session loop and its notices, `ResidentEndpointCatalog`,
`ResidentProjectionHost`, dialling, the N4 policy scenario, the fixture
endpoints (`canary`, `resume`, `live_endpoint`), the receipt views (`view`,
`sessions`) and the WebRTC door) is the `graphshell-host` crate (stack lift
plan, L2 and after P5). Hosts that serve projections, and hosts that only
render projection receipts, depend on that crate, not on this port.

The servers Djinn runs (the application door's broker, the browser door's
host and its native-messaging envelope (`browser_carrier`), the device broker
and its `graphshell_native_host` relay, the local session, the identity
endpoint and its cards, `ResidentIdentity`, and the personal sync, carriage,
graph key and transfer staging hosts) are Djinn's `door` and `sync` modules
since the stack lift plan's P5. `ResidentMereProxy`, an endpoint forwarding
over the application door, is `graphshell_door::resident_mere_proxy`,
and the C4 WebRTC host fixture that serves it stays here (`c4_webrtc_host`,
feature `webrtc-session`). The port's identity scene test reads the identity
cards from `tests/fixtures/identity_cards.json`, which Djinn's identity
endpoint test keeps current.

The application side of the first-party door (admission, the app client, custody and its
clients, quarantine, the local endpoint, tracked tasks, the identity views,
`GraphshellIdentity` and `env_profile`, the shared envelope and frames) is
`graphshell_door`, features `projection-door` and `profile` (stack lift plan, L1,
2026-10-15; split out of `graphshell-endpoint` on 2026-11-06). Applications depend on that crate, not on this port.

Under `web` (portable, builds for `wasm32-unknown-unknown`):

| Module | Contents |
|---|---|
| `app` | `GraphshellApp`, `AppError`: local and remote projections through one `ClientState` |
| `product` | Graph-product operations and facets: `TransferScope`, `RelationFamilyFilter`, `EditableRelation` |
| `retained_content` | Pelt-backed held HTML/text/image/selected-clip sessions, portable content input and a shared-device texture/scene producer |
| `capture` | `HistoryCapturePolicy`, `BrowserVisit`, `NormalizedVisit`, `CaptureBackend` |
| `capture_dataset` | `capture_host_dataset`: captured pages and the links followed between them as a `scenomise.host-dataset/v1` for the read-only viewer. `cargo run -p graphshell --no-default-features --features browsing-dataset --bin browsing-host-dataset -- DELIVERY.json RESOURCE` replays a Companion delivery into a fresh in-memory host and prints it. |
| `browser_storage` | `StoragePersistence`, `decide`, `status_line` |
| `transfer` | `prepare_transfer`, `apply_transfer`, `TransferRequest`, `TransferAuthorization`, the content facet; the records are `pandect::transfer` (engine split D70) |
| `transfer_endpoint` | `TransferSourceEndpoint`, `TransferBeginV1` |
| `goal_surface` | The goal surface's view, model and `suggest`; its provider, facts and door are `graphshell_host::goal_surface` |

Modules that were once here and moved out (engine split, slices 1 and 2):

| Was | Now |
|---|---|
| `access` | `pandect::access` |
| `personal_sync` | `pandect::personal_sync` (feature `personal-sync`) |
| `kept_text` | `eidetic::kept_text` |
| `mere_host`, `handlers`, `session_item`, `resident_host` | `graphshell_host` modules of the same names |
| `coop` | `graphshell_host::coop` |
| `declaration` | `graphshell_door::declaration` |
| `receipts`, `carriage` | the resident's `sync` modules (`ports/mere-resident/src/sync`) |

## Features

| Feature | Scope | Key dependencies |
|---|---|---|
| `native` (default) | Admitted sessions, native transports, Personae composition, the binaries | `graphshell-endpoint` (`network`, `stdio`), `notochord`, `transport`, `personae`, `session-runtime`, `ssh-agent-lib`, `ssh-key`, `light-file-dialog`, Tokio |
| `web` | The portable graph and canvas cone | `mere` (`graph`, `canvas`), `chartulary`, `eidetic`, `muniment`, `url`, `sha2` |
| `personal-sync` | `native` + `web` + device synchronization | `muniment/redb`, `p2panda-core`, `stickleback` |
| `coop` | One chosen graph, owner and named guest; standalone or attached to an existing resident host | `native`, `web`, `muniment/redb`, `graphshell-client/pump` |

Crates under `crates/` may not depend on this package.
`scripts/check_port_boundaries.py` enforces that, checks that `graphshell` has
exactly one manifest, and checks that the `web` cone's dependency tree excludes
Turnstone, Genet host packages, and Servo runtime packages.

## Binaries

| Binary | Required features |
|---|---|
| `g1_receipt` | `native` |
| `g4_sessions` | `native` |
| `g5_peer` | `peer-probes` |
| `n4_policy_receipt` | `native` |
| `h4_identity_receipt` | `native` |
| `h4d_browser_receipt_host` | `native` |
| `h4e_browser_import_receipt_host` | `native` |
| `h4f_agent_probe` | `native` |
| `h6_transfer_peer` | `peer-probes`, `web` |
| `h7_sync_peer` | `personal-sync` |

## Browser surfaces

`web/Cargo.toml` is a separate package, `graphshell-web`, whose `[lib] path` is
`../src/web.rs`. It is a `cdylib` composing this port's `web` cone with Mere
Canvas, Cambium over Genet's DOM and layout seam, and NetRender over a WebGPU
canvas. Its browser dependencies stay out of the `graphshell` package.

### Turnstone in a browser tab (development)

The product build links the [Turnstone library](../../src/lib.rs) and reads
the same [application definition](../../application/turnstone.toml) as the
desktop. Both use Platen's pane workspace, Cambium's workspace view and
Turnstone's pane registry, Roster and drawer placement. For a local run from the Turnstone repository root, use a `wasm-bindgen` CLI
matching the resolved package and the `wasm32-unknown-unknown` Rust target:

```powershell
$env:CARGO_TARGET_DIR = 'C:\t\cargo-targets\turnstone'
cargo check -p turnstone --lib --target wasm32-unknown-unknown
Set-Location ports/graphshell/web
cargo build -p graphshell-web --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir pkg "$env:CARGO_TARGET_DIR\wasm32-unknown-unknown\debug\graphshell_web.wasm"
node scripts/package-authoring.mjs
python -m http.server 8080 --bind 127.0.0.1
```

Open [Turnstone](http://127.0.0.1:8080/turnstone.html). Choose **Search**,
type an address, and select **Save to this Mere** to retain its URL in the map.
Reload at the same origin, open Search and type the same address to find
the saved entry. **Open in a browser tab** sends an HTTP(S) destination to
the enclosing browser. Saving an address does not capture the page body.
To exercise the fallback append `?render_backend=webgl2` to the app URL.

**Notebook tools.** Build [Graphshell's browser authoring package](https://github.com/merely-made/graphshell/tree/main/host/crates/script/authoring-host/web)
before running the packaging command above. It reads the sibling checkout
or accepts its authoring `web` folder as an argument. It copies the joint
component, local translator, licenses and reviewed bindings to
`pkg/authoring/` for the full Turnstone product. The read-only viewer
does not need these assets. Serve the package on HTTPS or loopback with
the execution and translation worker CSP headers shown in
[the browser runner](web/tests/run-personal-controls.py). The first visit
must reach **Available offline** before disconnecting.

Open **Panes → Open Knot notebook**. In an editable note, select text and
choose **Use selection as context**. Select a different passage and choose
**Review joint edit**. A saved, unchanged note can supply context while
editing another note in the same local notebook. Choose the bundled tool
or import a raw joint component, then inspect both selections before giving
access. Only the editable selection can change. **Undo** works in the note;
**Save note** remains a separate action. The tool cache excludes notebook
contents and imported files.

**Using the workbench.** Choose **Map** or **Read** on the activity rail.
Under **Panes**, choose **Read beside Map** or **Stack Map and Read**.
**Roster** opens the graph as rows. Its **Subgraphs** tab shows the live
session and selection folds. **Inspect** shows details about your
selection; **Arrange** contains the workspace and presentation controls.
The drawer overlays the content when less than 900 logical pixels remain
after the rails. Reload at the same origin to restore the pane layout and
active pane. This saves a workspace, not a cross-device copy of the profile.

When the split no longer fits, use the tabs to switch between its panes,
including any open drawer. Widen the window to see the original split. This also works for documents
split inside Read. It does not change the saved split proportions.
On narrow screens, choose **Address or search** (**Search** at the
smallest width) to type across the full toolbar. **Peek**, **Layout**
and **Related** move into **Panes**. Press Escape to leave the editor.

**Two views of a page.** Choose **Panes → Duplicate view** in the
browser or **Duplicate view** in the desktop command palette. The new tab
appears beside the original. In a retained reader it starts at the same
passage with the same appearance and a copy of both directions of reading
history. Subsequent changes belong to that view. This does not clone a
running website’s forms or scripts.

Use the compass for **Back** and **Forward**. A single arrow moves through
the focused reader’s history. A double arrow follows the wider trail, for
example back to Map. Hover or focus the button to see where it leads.

**Find the page you’re reading.** The diamond in Map and **Roster → Nodes**
marks the last active reading tab in that graph. A highlighted row is a
graph selection and can be a different page. Switching tabs or using the
reader’s Back and Forward moves the diamond without moving the camera.
For a page offscreen, follow the chevron at the edge of Map. A filter or
fold that hides the node also hides the indicator. Switch to **Map** on
the activity rail to keep your selection and camera. Use **Show in Map**
(**Show page in Map** on desktop) to select the page and bring it into view.

On desktop a duplicate live page loads separately when visible. The two
views can use the same site sign-in where the engine supports it. Following
a link in one view leaves the other on its original document.

Opening the same saved item again keeps the current view if it shows that
item, otherwise it selects the first matching tab in layout order. Choose
a particular tab to go straight to it. Closing one leaves the other and
the graph item intact.

**Moving a pane in the web build.** Select the pane, then choose
**Panes → Detach pane**. Keep the original tab open while working. It
handles input and saves. If the popup cannot open, the pane floats in
the page. **Return pane** or closing the popup puts it back in the
original window. Each window has its own drawing area. Resizing the popup
does not resize the original window.

If the original tab closes, use **Take over**. The
window checks the writer lock, profile, application, session and saved
revision before reopening. If prompted, use **Save unsent changes** to
keep a local copy for review. Those actions are not replayed automatically.
Cancelling a file picker leaves the changes pending. If the browser uses
a download instead, verify the download before closing the window. The
replacement window keeps a link to download the copy again.

**Personal layout and saved arrangements.** Tabs, split sizes and floats
save with the session. In the web arrangement editor, **Unlock** begins an
explicit edit. Use **Undo** or **Redo** before **Apply**, or **Discard** to
leave the saved layout unchanged. A refused save is not a successful edit.
Under **Arrange**, look for the refusal, retry a failed write or discard the
pending personal change.

**Name a layout.** Open **Arrange → Named arrangements**. Enter a new
name and choose **Apply** beside the name to capture the current layout.
Choose **Apply named arrangement** to save it. **Open** restores the
panes, reading splits, tabs and duplicate views in that graph. If a pane
or document is missing, the current layout stays in place.

To replace a saved arrangement, choose **Edit**, arrange the workspace,
then use **Capture current layout**. **Undo capture** and **Redo capture**
change the draft. **Discard draft** leaves the named copy alone. Your
personal layout keeps working independently. Named copies exclude
reading history, scroll positions and personal settings.

**Adjust pane sizes.** In **Arrange → Pane minimums**, enter a width and
height in logical pixels, for example `320x180`, and choose **Apply**.
Other sessions of this project and workspace use those minimums in this
local profile. **Reset** follows the current project default again.

**Opening another project.** Start with a copy of the application TOML.
Set its own `id`, choose `turnstone.graph` or `turnstone.workbench` as the
workspace root and list the other pane under `tools` if wanted. On desktop,
run `turnstone --inspect-application FILE --entry start` to check the entry
without opening a profile, then `turnstone --application FILE --entry start`.
In a local copy of `turnstone.html`, put the TOML inside a
`<script type="application/toml" id="turnstone-application">` element
before the module script and set `data-entry="start"` on the mount.
Omit both for stock Turnstone. Inspect the mount's `data-unavailable-tools`
for missing providers. A missing required entry or root prevents launch.
Browser layouts are keyed by application and workspace within the graph;
projects using the same local profile can still see the same graph.

In the existing `[workspaces.main.settings]` section, use quoted keys and
string values. Sizes are `widthxheight` in logical pixels. For example:

```toml
"minimum.turnstone.graph" = "320x180"
"minimum.turnstone.workbench" = "300x200"
"forme.members" = "256"
"forme.remembered_ids" = "1024"
"forme.depth" = "32"
```

The three Forme values above are the defaults. `forme.members` counts
open views, so two tabs for one page count twice. Limits must be positive,
remembered IDs must cover the open tiles, and split depth cannot exceed 127.
Inspect the project before using a smaller limit with an existing session.
A layout over the limit must be preserved, not truncated.

**Page source.** The native app reads three more settings in the same place
for its source viewer:

```toml
"source.shown_kib" = "4096"
"source.coloured_kib" = "1024"
"source.wrap" = "true"
```

The first two limit how much of a page's source is shown, and how much of it is
coloured. Both must be positive.

**Overview.** Two more settings there limit the native app's Overview of a large
map:

```toml
"overview.buttons" = "64"
"overview.links" = "4096"
```

The Overview draws every page, and a click opens the page nearest to it. The
first setting is how many pages also get a button that the keyboard and a
screen reader can reach: the selected page, the pages it links with, then the
pages with the most links. The second is how many links are drawn. Beyond it,
an even sample of them is. Both must be positive.

**Saving.** The native app writes a session in the background, and one setting
there says how busy that may keep it:

```toml
"saving.busy_percent" = "20"
```

It is the largest share of the time spent writing while changes keep coming. At
20, a save that took 100 ms is followed by a rest of 400 ms, and everything that
changes in the meantime goes into the next save. It must be from 1 to 100.
Closing a session or the app always saves at once.

**Embedding preferences.** Pass an optional saved JSON object to
`Application::load_pane_minimums` before mounting. Its keys are pane IDs
such as `turnstone.graph`; its values are strings such as `320x180`.
`panes::minimums::view` accepts `Application::minimum_controls()` and
returns changes to the host. Pass each change to `set_pane_minimum` with
a write callback. The host must report success only when the write has
succeeded. Failure leaves the previous sizes in effect. Reset removes
one key so the current application value takes effect. Both stock hosts scope this record
to the local profile and application workspace, independently of the
named arrangements in a graph.

Use one writer tab at a time. The origin owns the profile key in local
storage and the graph in IndexedDB (`turnstone-local-v1`). A different
origin, port or browser profile has separate data. Clearing site storage
can erase that data. The development package is not the public viewer or
a deployable release. Desktop panes and service providers remain incomplete
on this host. For a read-only site use the separate viewer build.

### Instrument retained-data reference workspace

`web/workspace.html` opens the existing local-mere reference route
(`tree.html?app=local`) with Instrument presentation. It reuses the current
IndexedDB graph/session store and Forme workbench. Graph and tiled views show
the same material, with a stable session caption and shared Cambium pane
headers. The title, inspector and controls consume the existing Tabard
application appearance. Read-only presenter and generated/fixture routes
retain their existing framing; the Instrument authoring sheet is excluded
from the no-default viewer build.

This is a local retained-data reference entry, not a new store or a live
cross-app resolver. An app's mere represents retained material using the
app's useful views. Cross-domain use still requires the existing admitted
source/owner and portable clip/live-entity paths; opening a scene does not
copy data or grant another domain's operations.

### September 5 practice workspace proof

`web/practice.html` is a current-tree browser proof over one disclosed
Woodshed comparison. Relations, pitch-membership Compare, and History use
typed occurrence/comparison selection. Save/reopen validates source identity,
revision, occurrence IDs, and the complete comparison disclosure before it
restores the bounded workspace state.

The same WASM component runs in `web/practice-embed.html`; that page is an
embedded-wrapper proof, not the native Woodshed application. Relations use
real Seiche dragging, Grid/Scatter recipes, fixed-60 Hz physics with at most
three substeps, demand-driven redraw, and retained Cambium/Genet/Netrender
faces. Projection fields are not wired into this proof yet.

Build the web package and serve `web/` over loopback HTTP. Run the standalone
walkthrough at `practice.html?scenario=scenarios/practice_workspace.scn`, the
same-origin reopen at `practice.html?scenario=scenarios/practice_reopen.scn`,
and the wrapper check at
`practice-embed.html?scenario=scenarios/practice_embedded.scn`. The
current `docs/receipts/practice_workspace_receipt.json` carries the
current-tree receipt; it is not a release or final benchmark.

Its lib root is `#![cfg(target_arch = "wasm32")]`, so it compiles to nothing on
a native host and `cargo check --workspace` does not cover its code. Check it
for the target it is for:

```
cd ports/graphshell/web
cargo check --locked --offline --target wasm32-unknown-unknown
```

`scripts/cross-repo-smoke.ps1` runs this alongside the workspace gate.

[`web/extension`](web/extension) holds the Chromium and Firefox extension and
the `org.mere.graphshell` native-messaging registration.

The desktop resident is [`djinn`](../djinn), not a Graphshell binary. Djinn
owns persona-held stores and exposes these Graphshell session brokers; this
port stays independently usable for local session and admission composition.

## Where to look next

[`docs/`](docs) holds the dated receipt notes for each landed slice.
[`docs/receipts`](docs/receipts) holds the committed receipt artifacts and the
commands that regenerate them.

## Application appearance

The existing full web app (`index.html`, `co_op.html`) and the saved tree app
(`tree.html?app=local`) consume shared Tabard themes. Open **Appearance**, choose
a built-in or previously imported theme and a mode, or paste the JSON exported
from the shared Tabard workshop and choose **Import theme**. Import selects that
theme; its attached custom authoring modes appear alongside Light, Dark,
High Contrast Light and High Contrast Dark. This application is a consumer of
the workshop's existing theme definition, not a second theme editor.

The origin's `graphshell.application.appearance.v1` localStorage record contains
the selected shared `ThemeChoice` and imported shared definitions. Each choice
or import is persisted before it becomes active. Failed parsing or storage
leaves the valid preference active. Corrupt stored intake is reported and left
in storage; the application uses its built-in fallback until the user saves a
valid choice. Missing stored identities and modes retain the requested choice
and show Tabard's resolution diagnostic. The IndexedDB graph database,
projection definitions, remote session revisions and graph authority remain
owned by their existing systems.

Only roots explicitly marked `data-appearance-application` consume this origin
preference. The tree additionally requires its existing `app=local` product.
Bare generated/fixture/dataset trees and embedded roots consume the composing
host's inherited `--tabard-color-*` variables. They neither read nor write the
application preference or mount an appearance picker. The existing
`data-owns-title` marker continues to decide title ownership, including error
reporting. `embed.html` supplies a light role set to demonstrate this separation
after the same origin has saved a different standalone preference.

The optional Moot capsule panel follows these same composing-host roles. Its
review, grant, turn, keep and close lifecycle remain the existing applet host's
responsibility. Appearance refresh retains the applet stylesheet and changes
only the host's presentation mapping.

Derived modes use the shared explicit-mode Tabard/Tinct artifact. For an
attached authored mode sheet, Graphshell supplies the shared default built-in
roles for omitted properties and then appends the **exact authored CSS rules**
after its application role mapping in the existing Genet stylesheet cascade.
It does not claim to derive arbitrary CSS from the imported theme's seeds.

Canvas and the browser semantic overlay use browser-computed shared colors.
An invisible same-origin document evaluates the sheet without injecting its
selectors into the containing page. Canvas backdrop and edges consume
`--gs-canvas-background` and `--gs-canvas-edge`, defaulting to
`--tabard-color-bg` and `--tabard-color-text-dim`. Retained derived faces use
primary, secondary, tertiary, success, danger and text through Pictograph's
shared `DerivedFacePalette::from_palette` mapping, including its existing
companion-color blend. Graph node selection/focus/status remains semantic
canvas state. The local executable projection preview shares the same sheet;
remote presentation continues to own its authored scene.

For CSS that needs to affect Canvas or semantic DOM paint, set the shared
properties at `:root` in the attached sheet, or inherit them onto the embedded
component. Arbitrary selector rules such as `.topbar { border-width:4px; }`
remain authoritative for Genet chrome; they do not redefine Canvas colors.
The role bridge is the documented seam, with explicit shared defaults for
omitted roles. It is not a separate renderer or CSS-to-seed conversion.

### Read-only viewer delivery

From the Mere root, build the read-only package with the pinned toolchain and
`wasm-bindgen` 0.2.129:

```sh
python3 ports/graphshell/web/scripts/build-viewer.py --out-dir /tmp/graphshell-viewer-pkg
python3 ports/graphshell/web/scripts/test_viewer_budget.py
```

The builder uses the standalone web lock, `--profile viewer` and
`--no-default-features`, once: the one artifact, `webgl2/`, the WebGL2 presenter
without Classic Vello, which every browser loads whether or not it has WebGPU (Mark,
2026-11-08, after the WebGL2 receipts; the host plan's T7 has the evidence and the
browser-support ruling). It is built with `without-table-layout`, which compiles
Genet's table layout out (the viewer lays out no HTML table). `--with-webgpu` also builds
`webgpu/` (the WebGPU presenter with Classic Vello) as a comparison build, which
`viewer.js` loads only for an explicit `?render_backend=webgpu`. The viewer profile selects size optimization and full
LTO; the full application's release profile remains separate. It writes
`viewer-delivery.json` with source, compiler, profile, asset hashes and sizes,
then rejects a package that exceeds any interaction cap at gzip level 6 or 9:
Wasm 3,670,016 B (3.50 MiB, per artifact; Mark's 2026-11-07 "Ratchet down"
ruling, second step, applied 2026-11-08 once the viewer's main module left the
physics engine behind; 4.00 MiB was the first step, after 5.00 MiB the same day,
3.50 MiB on 2026-10-16 and 3.30 MiB on 2026-10-15, amending R157's 3.25 MiB; the
next step is scheduled in the host plan's T7), glue 20 KiB, mount 8 KiB, and the site history fixture
128 KiB. The build also packages the physics Worker module (`pkg/physics/`:
`graphshell_physics_bg.wasm`, its glue and `worker.js`, one for every page)
with its own cap, Wasm 655,360 B (0.625 MiB) gzip, outside the route's first
load. The viewer is engine-free (its artifact links no rapier or force
engine) and runs its physics in that Worker by default (`physics-worker-default`);
`?physics=inline` is ignored there, with a console warning and
`data-physics-inline-ignored` on the element. `--with-engine` builds the old
engine-linked artifacts as an explicit opt-in, where `?physics=inline` runs the
engine in the page; `data-physics-backend` on the element says which a page has;
see T7, step 3.
The published viewer draws only the graph. `page-controls` leaves out the canvas
toolbar, command dialog, inspector and physics lab; the page draws the options
and asks for changes through `data-host-request` (`select`, `inspect`, `clear`,
`fit`, `fit-selection`, `zoom-in`, `zoom-out`, `layout <id>`, `restore`, `pause`,
`play`), reading `data-selected`, `data-inspected`, `data-layout` and
`data-paused`. `without-scenarios` leaves out the scripted test driver. Both are
off in every other build.
The report remains available when the gate refuses a package. `--target-dir`
can keep a delivery lane's build artifacts isolated; `--offline` requires the
locked dependencies to be available locally.
No CI job runs this gate: repository Actions are disabled and the tree holds
no `viewer-delivery` workflow, so the gate is this builder plus
`test_viewer_budget.py`, run by hand. The same source builds to different sizes
at different checkout paths (the one webgl2 artifact, 3,011,023 or 3,012,846 B gzip6 at two paths), so the
package is not a reproducible profile across paths; measure from two checkouts.

Portable Platen excludes the unused document scene producer from this viewer.
Retained Pelt content is an explicit `retained-content` capability, enabled by
native defaults and by the web `product` feature. Standalone retained-content
examples must select that feature; plain `web` stays the portable graph model.
Native and product builds retain document layout, including its text capability.
Size acceptance does not establish browser acceptance or site deployment. A
site host must retain its separately budgeted frozen first reading and load the
qualified viewer only on interaction, with an explicit failure fallback.

### Appearance qualification commands

Run standalone commands from `ports/graphshell/web` so its committed getrandom
WASM configuration applies. Its generated lock is independent of Mere's root
lock; create it once before the locked gates if this checkout has none.

```sh
cargo generate-lockfile --offline
cargo check --locked --offline --target wasm32-unknown-unknown -j2
cargo check --locked --offline --target wasm32-unknown-unknown --no-default-features -j2
cargo check --locked --offline --target wasm32-unknown-unknown --features applets -j2
cargo build --locked --offline --target wasm32-unknown-unknown -j2
wasm-bindgen target/wasm32-unknown-unknown/debug/graphshell_web.wasm --target web --out-dir pkg
python3 -m http.server 8872
```

Run the portable adapter regression suite from the Mere root:

```sh
cargo test --lib --locked --offline -p graphshell --no-default-features --features web appearance::tests
```

Use one browser origin/profile for these full application scenarios, in order:

1. `http://127.0.0.1:8872/index.html?scenario=scenarios/appearance_modes.scn`
2. `http://127.0.0.1:8872/index.html?scenario=scenarios/appearance_reopen.scn`
3. `http://127.0.0.1:8872/embed.html?scenario=scenarios/appearance_embedded.scn`

The first drives the actual semantic controls, captures four canonical modes,
imports the attached CSS fixture, selects its custom authoring mode and rejects
corrupt JSON without losing the valid selection. The second proves a fresh
page reopens the same imported mode. The third proves the embedded role set
and containing page title/controls survive the saved app preference. Inspect
`window.graphshellScenario()` for completion, page/GPU failures, captures and
snapshot evidence. `graph-nodes` is included in the full app snapshot for
before/after graph authority checks.

Also open `tree.html?app=local` in that profile: it must reopen the same custom
mode, switch canonical modes through the same browser picker, update its
Genet overlay and Canvas, and reopen again. Bare `tree.html` and `dataset.html`
must expose `data-appearance-owner="host"` and no appearance picker. Review
actual browser captures and GPU/error gates; successful WASM checks alone do
not establish visual or reload acceptance.

## Retained content

The Workbench opens actual held bodies and verified selected text/WAV clips
through Pelt and Genet. Sessions are keyed by reading access, survive projection
rebuilds and tab hiding, and retire when that view closes or its source changes.
Closing a view does not erase the supplying Mere's bytes. Link effects are
resolved through existing retained graph addresses; other destinations report
that their content is unavailable. `.mereclip` intake uses Fleece validation
before admitting the bytes and creating the graph reference.
The shared Cambium Read toolbar adjusts text size and column measure using
Tabard reading intent. Those choices persist per access in the Forme workspace,
including while a layout draft is open, and do not enter layout undo or graph
history. Find uses the retained session's measured text, highlights and reveals
matches, wraps next/previous, and closes with Escape; search state is temporary.


The browser adapter reads the selected Mere's IndexedDB backend, plays verified
WAV bytes with host audio controls, and exposes positive `clip-max-parts`,
`clip-max-bytes` and `clip-max-record-bytes` options. Native consumers use the
same content host, input view and producer. The explicit
`?app=local&fixture=retained-content` acceptance source has its own database;
it is not a default capture operation.

Qualification and unresolved gates are recorded in the
[one-tree plan](../../design_docs/archive_docs/2026-10-28/2026-09-25_graphshell_one_tree_plan.md).
