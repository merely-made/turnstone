# turnstone

Turnstone is a local-first browser for shared, addressable places where people
talk, author, publish, and bring other webs into view. Its canvas relates
people, conversations, shared places, documents, services, and remote
resources in one durable graph. HTTP and the smolweb protocols are resource
and exchange lanes within that peer web rather than the product's boundary.

Turnstone composes the Merely family.
[Mere](https://github.com/merely-made/mere) is the linked-data engine that
holds the graph. [Graphshell](https://github.com/merely-made/graphshell) is
the host toolkit: Cambium views, the canvas, the Workbench and the Pelt
document surface. [Genet](https://github.com/merely-made/genet) lays out and
paints local and remote content. Murm supplies invited exchange; Gemot governs
durable moots; the Commons profile supplies shared graph and channel
convergence; and Knot owns authored documents.

<p align="center">
  <img src="assets/screenshots/tour.gif" alt="A nine-step tour of Turnstone: sample meres on the graph canvas, typing an address, the page joining the graph as a linked node, the page opened in the Workbench, a Gemini capsule and a Gopher menu tiled beside it, the Inspector, the Trail, and the command palette" width="900"><br>
  <sub>A short tour: type an address, watch the page join the graph, then read web, Gemini and Gopher side by side.</sub>
</p>

Be disclaimed: I use AI to develop this entire stack, as a tool, carefully, and with review.

## Build and run

Windows native builds need the MSVC C++ build tools, Windows SDK, CMake and
Ninja. A build with `weld` downloads CEF's matching binary distribution when needed;
set `CEF_PATH` to an existing matching distribution to reuse it. This is a native
SDK input, separate from Cargo's source redirects.

```sh
cargo run     # the turnstone window
cargo test    # unit tests
```

Turnstone takes Mere, Graphshell, Genet, Knot and the other family
repositories as git dependencies on their `main` branches; a plain
`cargo build` fetches them. Git ignores the generated `Cargo.lock`, which
records the revisions this checkout resolved. Each commit's resolved graph is
recorded in a Git note: `house resolved show <commit>`.

The default build uses Genet for the native UI and document lanes. Additional
engines are selected with `servo`, `weld`, `scry`, `nomadnet`, `wasm`, or
`lua`. Desktop mods already use Wasmtime. Selecting `wasm` adds the
participant host. Invited graphs use Graphshell's co-op transport by default.
Foreign browser processes are constructed when a card selects that
engine, after the host device exists.

| Feature | Engine |
| --- | --- |
| `scripted-webgl` | Genet's scripted HTML routes on Bole or Vano, with WebGL |
| `weld` | Bundled Chromium (CEF) in an off-screen tile, on Windows and macOS |
| `scry` | The Windows system webview (WebView2) |
| `servo` | Upstream Servo views, imported through Graft |
| `nomadnet` | NomadNet pages over Reticulum, through Retinue |
| `wasm` | Wasm participants on Wasmtime |
| `lua` | Lua control scripts on Didgeridoo |

Services are also explicit build selections:

| Feature | Admitted service | First demand |
| --- | --- | --- |
| `audio` | Redshank native decoder/device backend | Loading media or starting a voice preview |
| `authoring` | Knot's local/resident endpoint engine | Opening a document or inserting a clip |
| `peers` | Places and private document sharing; includes `authoring` | Opening a place or showing/using a sharing pane |
| `inference` | Resident answer client and installed Distillery surface | Mounting an answer surface |
| `workshop` | Alembic native workshop and worker | Opening the workshop |
| `sky` | Analytical Sky pane | Mounting its surface or applying a calculation |
| `diagnostics` | Resident device-receipt reader | Showing or refreshing its pane |
| `endpoint-process` | Explicit subprocess endpoint adapter | Opening a document through that endpoint |

`cargo run --release --features audio,authoring` composes those two services;
`full-services` admits all eight. It does not enable the optional engines.

### Browsing with a hosted engine

For Servo on Windows, run the build helper from the repository root:

```powershell
python scripts/build_servo_windows.py                       # Servo
python scripts/build_servo_windows.py --features weld,scry  # all three browsers
```

Add `--release` for a release build. The helper builds `turnstone.exe`,
then copies `libEGL.dll` and `libGLESv2.dll` from that Cargo invocation's
`mozangle` output beside the executable. Run it again after updating Servo
or if Inspector reports missing ANGLE files. Plain `cargo build` does not
stage those DLLs. Weld recognizes a CEF distribution beside the executable.
If CEF ships a different ANGLE pair, keep CEF in a separate directory and
set `TURNSTONE_CEF_PATH` to it for direct development launches.

Ordinary HTML opens with Livery. For a site that needs scripts, focus its
page and search the palette for **Always open**. Pick an available engine
for that origin. The choice follows the session across restarts and covers
other paths on the same scheme, host and port. Subdomains have their own
choices. **Forget** removes the site choice. A page viewer chosen in the
Inspector still wins. **Use site default for this page** clears that override.
If a remembered site engine is unavailable, automatic routing applies.

Right-click a link to **Keep link on Map** or **Open link in a new tile**.
Where the engine supplies a link and its click modifiers, Shift-click keeps it
and Ctrl-click opens it in a tile. A new-window request carrying only a web
address offers these actions on the focused page. Opening that address does
not preserve a popup's JavaScript opener or sign-in state.

When Scry says **server or proxy**, check the requesting host and port
before signing in. Turnstone asks each time and does not remember that login.

Weld and Scry use the configured Downloads folder. Check Downloads for
the transfer's status, bytes and destination or failure. The page stays open.
An interrupted result means Turnstone lost contact before the engine reported
an outcome. After device loss or a page process crash, focus the affected
page and use **Reload** to reopen it. Unsaved form state may be lost.

## Status

Working reference host.

What runs today: the graph canvas (pan / zoom / isometric, deterministic
layout strategies); a summonable omnibar (find / go / actions lanes);
back, forward, reload; clean-room `genet.livery`, Reader and native smolweb
document lanes, plus optional hosted engines, with site and page viewer
choices; retargeting panes (Roster, Trail, Gloss and Inspector) and a
platen-tiled Workbench; multi-window lenses with identity-preserving pane and
tile tear-out; and multi-session (`sessions/<id>/` with a switcher and
restart restore). Dated scenario receipts record their exact native behavior
and accessibility scope; broader human accessibility acceptance remains open.

Read projections use the shared Cambium toolbar for text size, column width,
and Find. Text and measure choices persist per pane and reading access;
search text, match position and display density are temporary. Native chrome
resolves logical sizes for each window's display, independently of the reading
surface and the saved UI zoom.

The live place port composes Personae, Gemot and shared graph/chat convergence.
Recorded native place scenarios cover shared addresses, reader write refusal,
reconnect and a founder-held Knot document edited through its projection.
That document path depends on its holder being online. The exact scope is in
the [place port plan](design_docs/archive_docs/2026-11-02/2026-07-28_turnstone_place_port_plan.md).

The live plan is `design_docs/2026-11-02_architecture_plan.md` (cut from `design_docs/archive_docs/2026-11-02/2026-07-10_turnstone_architecture_plan.md`); the
founding brief is `design_docs/2026-07-08_turnstone_founding.md`.

## Screenshots

<p align="center">
  <img src="assets/screenshots/canvas.png" alt="Turnstone's graph canvas holding three sample meres, alpha, beta and gamma, with their documents drawn as pictograph tiles under the Cambium chrome" width="900"><br>
  <sub>Three sample meres on the graph canvas. Each tile is a document; the chrome carries navigation, Keep, and the pane menus.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/overview.png" alt="Turnstone graph canvas beside its Overview pane, a minimap of the whole graph with the focused node ringed" width="900"><br>
  <sub>The Overview pane keeps the graph's whole shape in view while the canvas stays on the focused node.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/workbench-split.png" alt="Turnstone Workbench with three tiles side by side: the merelyllc.com home page, the Project Gemini capsule and the Floodgap Gopher menu, each in its own palette" width="900"><br>
  <sub>The Workbench tiles graph nodes as live documents: a web page, a Gemini capsule and a Gopher menu, each through its own document lane.</sub>
</p>

<p align="center">
  <img src="assets/screenshots/inspector.png" alt="Turnstone Inspector pane beside three Workbench tiles, listing the focused Gopher node's title, address, viewer and engine" width="900"><br>
  <sub>The Inspector follows the active pane: the node's record, its viewer, and the engine that drew it.</sub>
</p>

The canvas and Overview images come from `scenarios/readme_screenshots.scn`,
which runs offline. The tour, the Workbench image and the Inspector image come
from `scenarios/readme_live_screenshots.scn`, which needs the network. Run
either with `TURNSTONE_SCENARIO` set to the file, a fresh `TURNSTONE_ROOT`,
and `TURNSTONE_CAPTURE_DIR` for the frames.

## Using the navigation bar

The compass sits before the address. A single Back or Forward chevron steps through the page's history; a colored double chevron follows the Trail. Hover or focus a button to see its name.

**F6** takes the keyboard from the page to the toolbar, then to the activity rail,
the reading tiles and the pane tabs, and back to the page. **Shift+F6** goes the
other way round. In each of them **Tab** and the arrow keys move from button to
button, **Enter** or **Space** presses one, and **Escape** returns to the page. A
pane that you open this way takes the keyboard, so **Tab** goes to its first
control. The down arrow opens a button's menu. In a menu with two columns the up
and down arrows stay in a column, and left and right go through all of it.
**Ctrl+F6** goes straight to the pane tabs.

Select **ⓘ** beside the address to open the **Connection report**. On a
narrow bar, choose **Panes → Connection report**. The Inspector shows the
same details for the page it follows. For a completed HTTP document, compare
the page and response origins to see whether they differ. The report covers
the main document. Hosted viewers manage their own connections.

Web search stays off until you choose a provider. For results that work
without page scripts, choose **DuckDuckGo HTML (no JavaScript)** under
**Settings → Web search**.

When the window narrows, open **⋯ (Panes)** for actions that left the bar, including Reload or Stop. Use **Toolbar at bottom** or **Toolbar at top** there to move the row. If the address becomes a magnifier, select it or press **Ctrl+L** to edit in the wider address card. A warning **!** means the current page is not encrypted. Resizing keeps the edit and selection.

## Collections

A collection is a named set of pages, like a bookmarks folder, except that a page can
be in as many of them as you like. Select pages on the Map, right-click one and choose
**Add to collection…**, or run it from the command list for the page you are reading.
Type a name to make a new collection, or pick one from the list. **Remove from
collection…** takes pages out again. They stay on the Map.

A collection is itself a page on the Map, and shows what is in it when you open it. The
Roster lists all collections under **Subgraphs**. With a collection selected, the
command list also has **Rename collection…** and **Select the pages in …**. **New empty
collection…** makes one with nothing in it. When you delete a collection, its pages stay
where they are. Recover it, and those still on the Map are in it again.

## Settings

In Settings, **Theme colours on pages without their own** uses the current theme’s
surface and text for bare web pages and standalone plain text. Turn it off for
white paper and black text. A page that supplies a text colour, background
colour or background image on the root or body keeps its own styling. A page
can still choose a light or dark colour scheme.

**Reader colours** is independent. Choose **Theme** for the same paper and ink
with theme link, quote and code colours, or **Warm** for Reader’s fixed light
and dark colours. Changes apply to open tiles. Gemini and Gopher keep their
site colours.

**Draw the map on the graphics card** is on, and keeps large maps quick. Turn it
off if the map looks wrong on your computer: the change shows at once. A graphics
card that cannot draw the map this way uses the other way by itself.

**Page cache size in MB** is how much Turnstone keeps on disk of the web pages you
visit, so a second visit is quicker and loads less. It starts at 320. Set it to 0 to
turn the cache off and empty it. What one site loaded is never used for another site.
**Clear cookies and page cache** empties both, and signs you out of websites. Pages in
a system web view keep their own cookies and cache. **Reload** always asks the site
again; Back and Forward show the kept copy when there is one.

**Sites** shows what Turnstone keeps for a website and how its pages open. Pick a site
from the list or type its address. **Site settings…** in the Connection report opens the
same place for the page you are on, and so does the command list. There you can choose:

- the engine its pages open with, and their zoom. A page's own choice comes first.
- what happens when its pages ask for a new window: ask you, open it, or block it.
- whether it may use the camera, microphone, location, notifications and the clipboard.
- which of its cookies stay. Each has a button to remove it.

**Forget this site** clears all of that and the page copies kept for it, and signs you out
there. Its pages stay on the Map. **Put on the map** gives the site a page of its own that
lists its pages on that map. Engine, zoom and new windows belong to the map you set them
on. Permissions and cookies count everywhere, and cookies are shared by a whole domain.

Environment variables:

| Variable | Sets |
| --- | --- |
| `TURNSTONE_SCENARIO`, `TURNSTONE_ROOT`, `TURNSTONE_CAPTURE_DIR` | A scenario file to self-drive, the root it runs in (use a fresh one), and where its captures land |
| `TURNSTONE_GENET_ENGINE` | `bole` or `vano`: the default for pages whose viewer is Auto |
| `TURNSTONE_GPU_NODES` | `off` keeps the map off the graphics card for one run, whatever the setting says |
| `TURNSTONE_CLICK_SLOP_PX` | How far a press may move before it becomes a drag (default `4`) |
| `TURNSTONE_ONTOLOGY_DIR` | A directory holding your `lens.toml` and vocabulary packs |
| `TURNSTONE_CATALOGUE_LIFETIME_MS` | How long a site advertisement lives (default ten minutes, at most one hour) |
| `GRAPHSHELL_APP_ENDPOINT` | The Djinn endpoint the answer pane connects to |
| `CEF_PATH` | An existing CEF distribution for `weld` builds |

`TURNSTONE_CLICK_SLOP_PX` sets how far a contributed-pane mouse press may
move before it becomes a drag. The value is a finite, nonnegative number of
physical window pixels, default `4`; invalid values use the default. Set it
before starting Turnstone. A release must still hit the pressed target, and
Cancel always prevents a click.

## Guides

- [Practising with Woodshed](docs/practice_handoff.md): mark a phrase in local
  media or on a web page and send it to Woodshed.
- [Engines and services](docs/engines_and_services.md): what each optional
  engine and service needs, NomadNet and place routes, and the browser
  supplier status.
- [Retained answers](docs/retained_answers.md): asking a model about text kept
  from the current session.
- [Discovered sites](docs/discovered_sites.md): advertising and browsing site
  descriptions inside a place.
- [Local document history](design_docs/2026-12-01_graphshell_synthesis_plan.md#using-local-document-history):
  compare, restore and export a kept Markdown or Djot version.
- [Reviewing a proposed edit](design_docs/2026-12-01_graphshell_synthesis_plan.md#reviewing-a-proposed-edit):
  grant review, decide on a paired device and apply to the owning draft.
- [Kept versions in a Place](design_docs/2026-07-28_turnstone_peer_web_reframe.md#kept-versions-in-a-place):
  review, share, open and withdraw a protected document version.
- [Ontology packs and linked records](docs/ontology_packs.md): lenses,
  listening notes and saved linked queries.
- [Development](docs/development.md): sibling checkouts, source-size and
  dependency gates.

## History

Turnstone obviated mere's former `meerkat` crate on
2026-07-18: the behavioral deletion matrix went green and meerkat left mere's
tree, so the browser host now lives here as its own binary over the `mere`
library.

## License

MPL-2.0 (see LICENSE).

## Local checks

Run `python scripts/check_boundaries.py` for the 600-line source check, its
regression tests, and the Linux and Windows dependency checks. The command
uses the local Cargo cache. See [Development](docs/development.md#local-checks)
for checking one configuration.

Enable the commit checks with `prek install --allow-missing-config`; run
`prek run --all-files` alongside the existing local gates. Check definitions
live in `.pre-commit-config.yaml`, with source-size exclusions and exceptions
in `line-ceiling.toml`. Shared house style and rollout: `mere/design_docs/mere_docs/implementation_strategy/2026-10-30_house_style_plan.md`.
