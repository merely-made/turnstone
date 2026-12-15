# Turnstone and Graphshell synthesis and UI consolidation

**Date:** 2026-12-01
**Status (2026-12-01):** In progress. P1 landed. P0 and P2–P6 are open: each has a first slice in the tree and unmet done-conditions (see Progress, audit entry).

**Scope:** Reconciling the two parallel Cambium graph-browser implementations in this repository—native Turnstone (`../src/`) and the relocated Mere reference host (`../ports/graphshell/src/` and `../ports/graphshell/src/web_tree.rs`)—into one domain layer, one shell and pane architecture, and one calm visual grammar, while preserving the read-only WebGL2 site viewer (`T7`) and `Turnstone Companion` browser extension (`H5r`) tracked in [the Graphshell host plan](2026-10-28_graphshell_host_plan.md).

Receipts from this plan's runs go to `archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md`, never into this plan ([DOC_POLICY](DOC_POLICY.md) §8).

## Decisions

### graphshell_synthesis D1: resident records publish through `ContextIndex` (2026-12-01)

Mark, 2026-12-01, asked whether P3's side-channel (`ExternalRecordMirror`, keyed by `"invited"` or `resident:<domain>`) should stay: "Extend ContextIndex". A resident or invited pane's focused record is published per pane like every other pane's context, and the mirror is deleted. A provider's session hands the record over through Cambium's contract (D4), shaped as D7 says.

Links: area panes · plans P3 · summary external records publish through ContextIndex, not a second channel

### graphshell_synthesis D2: Graphlets shows real subgraphs (2026-12-01)

Mark, 2026-12-01, asked what Roster's Graphlets tab shows: "Real subgraphs". The connected-components rows are removed; the tab reads `incipit::roster::build_subgraph_rows` once Turnstone has a subgraph source, and is empty until then.

Links: area roster · plans P4 · summary Graphlets lists subgraphs, never computed components

### graphshell_synthesis D3: the Utility Drawer holds the plan's tools only (2026-12-01)

Mark, 2026-12-01, asked whether the nine kinds P2 placed in the drawer stay: "Plan's five only". `Inspect`, `Arrange`, `Trail` and `Resource neighborhood` open in the drawer, with `Relationships` when it is a pane kind; `Settings`, `Gloss`, `Transcript`, `Device receipts` and `Frozen projection` open beside the focused pane. Placement is a property of the pane's registry entry.

Links: area panes · plans P2 · summary drawer membership is Inspect, Arrange, Trail, Relationships, Resource neighborhood

### graphshell_synthesis D4: sessions publish records through Cambium's surface contract (2026-12-01)

Mark, 2026-12-01, asked where a provider's session hands its record to the app, a Turnstone-side outbox or Cambium's contract: "Cambium contract method". `cambium::RetainedSurfaceSession` gains an additive provided method and Cambium a host-neutral record type, so every host's sessions can publish context; Turnstone's shell reads it into `ContextIndex` per pane (D1).

Links: area panes · amends graphshell_synthesis D1 · plans P3 · summary a session's published record is part of Cambium's surface contract

### graphshell_synthesis D5: the tab is Subgraphs; folds first, then forme-tree subgraphs (2026-12-01)

Mark, 2026-12-01, asked which source feeds the tab, folds by membership relation or incipit's `SubgraphRef`: "I do wonder if graphlets weren't obviated… but i'm down with both, 3". They were: Mere's `TERMINOLOGY.md` retired *graphlet* for *subgraph* on 2026-09-05, so the tab is named `Subgraphs`. It lists folds (the grouping in `ports/graphshell/src/web_tree/grouping.rs`, lifted to `graphshell/host`) as its first section, and `SubgraphRef` rows through `build_subgraph_rows` as a second once Turnstone holds a `GraphTree`.

Links: area roster · amends graphshell_synthesis D2 · applies mere TERMINOLOGY graphlet retirement · plans P4 · summary Subgraphs lists folds, then forme-tree subgraphs

### graphshell_synthesis D6: lifts go into the existing host crates (2026-12-01)

Mark, 2026-12-01, asked to ratify where P0's lifts landed and place the remaining five: "Ratify, same for the rest". Pure graph operations go in `incipit` or `graphshell-host`, Cambium views beside `cambium`; there is no `graphshell-ops` crate.

Links: area stack · plans P0 · summary lifted modules fold into existing host crates

### graphshell_synthesis D7: `SurfaceRecord` carries `id`, `title`, and `DetailSection`s (2026-12-01)

Mark, 2026-12-01, asked what shape D4's host-neutral record takes: "SurfaceRecord over DetailSection". `RetainedSurfaceSession::published_record(&self) -> Option<SurfaceRecord>` (`graphshell` `10a0a051`) carries `id: Option<String>`, `title: String`, and `sections: Vec<DetailSection>`, forwarded by `RunnerSurfaceSession::with_record` and `ContainedSession` so any host inspector can render a session's focused record without coupling Cambium to `chirograph::PortableCardV1`.

Links: area panes · amends graphshell_synthesis D4 · plans P3 · summary `published_record` returns `SurfaceRecord { id, title, sections }`

### graphshell_synthesis D8: Overview replaces Gloss in UI labels and scenarios (2026-12-01)

Mark, 2026-12-01, asked how P2 should resolve `Gloss` vs. `Overview` and the ten `.scn` scripts invoking `act Open Gloss pane`: "(Recommended) Update the .scn scripts and display labels to Overview in P2 (retire 'Open Gloss pane' cleanly)". P2 renames the user-facing display label and palette action to `Overview` (`Open Overview`) and updates the `.scn` scripts in the same cut, keeping no `Open Gloss pane` alias while preserving serialized `turnstone.gloss` schema/kind tags.

Links: area panes · plans P2 · summary Overview replaces Gloss in display labels and the ten .scn scripts; no action alias

### graphshell_synthesis D9: a page is mounted in a tile; a tab is only a handle (2026-12-02)

Mark, 2026-12-02, asked which nouns the browser-facing UI uses for the thing called document, node, reading, tile, tab, page, source and member: "I think the idea is that it's a recursive tiling system, the workbench. It doesn't have to say “workbench tile”, but tile makes more sense than a tab, especially since the tab doesn't always have to be present (could think of alternate ui). I like page and tile. A tab is a handle, not a content view mounted on a window or pane (a tile)". A *page* is what is loaded; a *tile* is the content view the workbench mounts in a window or pane; a *tab* names only the handle, where a tile shows one. Commands say `tile` (`New tile`, `Close tile`, `Next tile`), never `workbench tile`. `Node` stays Map's word and `source` the word for a kept page (Claude's reading, not ruled).

Links: area chrome · plans P2 · summary page is the content, tile is where it is mounted, tab is only a handle

### graphshell_synthesis D10: the pill shows the address (2026-12-02)

Mark, 2026-12-02, asked what the top bar shows, where today it shows title crumbs and the address sits in the bottom status row: "Address in the pill". The centre pill shows the focused tile's address, the title moves to the tile's identity bar, scope ancestry opens from the Up arrow, and the bottom row is free for a hovered link's target and load status.

Links: area chrome · refines Unified UI §1 · plans P2 · summary the centre pill shows the focused tile's address

### graphshell_synthesis D11: suggestions follow focus; the default Enter action is a mere's setting (2026-12-02)

Mark, 2026-12-02, asked what plain text in the Omnibar does, where today it searches the graph only, and was offered graph results first with a final web-search row sent to a provider chosen in Settings (none by default): "1, unless on a tile, then web search first. The suggestions should pop up depending on what is in focus when you click the omnibar." The Omnibar orders its suggestions by what held focus when it opened: from a tile, web search leads; from Map or any other surface, graph and saved-source results lead and the web row comes last. Refined the same day: "the default enter action should be settable. A woodshed mere wouldn't web search by default, but a turnstone mere might." What Enter does with plain text is a setting a mere carries, so the focus ordering above is one mere's default and not the rule for all: a Woodshed mere can keep Enter on its own graph while a Turnstone mere sends it to the web from a tile. Nothing is sent until a provider is chosen (Claude's reading of option 1; with none chosen the web row offers to choose one). Where the setting is stored and its values are not ruled.

Links: area chrome · plans P2 · summary Omnibar suggestions are ordered by the focused surface; the default Enter action is set per mere

### graphshell_synthesis D12: the full conventional shortcut set (2026-12-02)

Mark, 2026-12-02, asked which shortcuts Turnstone carries beyond `Ctrl+L`, `K`, `R`, `F`, zoom, `Alt+←/→` and `Ctrl+Shift+T`: "Full conventional set". Added: `Ctrl+T` (new tile, opening the Omnibar), `Ctrl+W` (close tile), `Ctrl+Tab` (next tile), `Ctrl+N` (new window), `Ctrl+D` (keep page), `Ctrl+H` (Trail), `Ctrl+J` (downloads) and `F5` (reload). One table serves canvas and page focus.

Links: area chrome · plans P2 · summary browser-conventional chords for tiles, windows, keep, Trail, downloads and reload

### graphshell_synthesis D13: Ctrl+L navigates the focused tile, Ctrl+T opens a new one (2026-12-02)

Mark, 2026-12-02, asked how the two chords differ, where a typed address always visited a node in the focused Map and only a clicked link navigated in place: "L in place, T new tile". With a tile focused, an address committed from `Ctrl+L` navigates that tile; `Ctrl+T` always opens the address in a new tile. From Map both add a node. The card said “as a clicked link does”, and a clicked link adds a node, so Mark was asked what a typed address does to the Map: “Same node, history grows”. The tile's node takes the new address under a typed transition (`Canvas::navigate_member`), Back returns to the page left behind, and that page is in the node's history and Trail, not a node in Map. Addresses with their own opening rules (saved sources, local recordings, retained clips, Titan, place-held documents) open as they did (Claude's reading, not ruled).

Links: area chrome · refines graphshell_synthesis D12 · plans P2 · summary a typed address reuses the focused tile from Ctrl+L and opens a new tile from Ctrl+T

### graphshell_synthesis D14: Next tile follows layout order (2026-12-02)

Mark, 2026-12-02, asked what order `Ctrl+Tab` follows, where the Workbench has a layout order and no recency list: "Layout order, wrapping". `Next tile` walks `platen::Workbench::open_members()` and wraps; `Ctrl+Shift+Tab` walks it backwards.

Links: area chrome · refines graphshell_synthesis D12 · plans P2 · summary Ctrl+Tab walks tiles in layout order and wraps

### graphshell_synthesis D15: Ctrl+J opens Overview at Downloads (2026-12-02)

Mark, 2026-12-02, asked what `Ctrl+J` opens, where downloads are a read-only section of Overview: "Overview at Downloads". The chord summons Overview with its Downloads section in view; a dedicated place can follow the bar's downloads indicator.

Links: area chrome · refines graphshell_synthesis D12 · plans P2 · summary Ctrl+J summons Overview with Downloads in view

### graphshell_synthesis D16: the full page and tile rename table (2026-12-02)

Mark, 2026-12-02, asked which labels D9 renames, with `Open node in Workbench` on 95 lines of about 40 scenario scripts: "Full table". `Open node in Workbench` becomes `Open in tile`, `Close workbench tile` `Close tile`, `Reopen closed reading` `Reopen closed tile`, `Reading tabs` and `Reading tiles` `Tabs` and `Tiles`, `Read document` `Read page`, `Show document in map` `Show page in Map`, `Keep node` and `Keep document` `Keep page`, `Find in document` `Find in page`, `Documents` `Pages`, and the `Reveal … document in Map` rows `Reveal … page in Map`. Scripts change in the same cut with no aliases (as D8). `Open document` (a Knot file), `Toggle live content` and Map's `node` keep their words.

Links: area chrome · applies graphshell_synthesis D9 · plans P2 · summary user-facing labels say page and tile; scenario scripts follow without aliases

### graphshell_synthesis D17: Close tile closes the active tab (2026-12-02)

Mark, 2026-12-02, asked which tile `Ctrl+W` closes when the tab in view differs from the node selected in Map, where it closed the Map-selected node's tile and a test pinned that: "The active tab". `Close tile` closes the tab the Workbench shows (the pane's own published member) and falls back to Map's selection only when the Workbench has published none. `Next tile` and `Previous tile` read the same active tab.

Links: area chrome · refines graphshell_synthesis D12 · plans P2 · summary Close tile closes the tab in view, not Map's selection

### graphshell_synthesis D18: Enter on plain text is one setting per focus (2026-12-02)

Mark, 2026-12-02, asked how D11's default Enter action is stored, where Turnstone has an application settings store and plain text only filtered graph nodes: "One setting per focus". Two application settings, `omnibar.enter.page` (Enter from a focused page) and `omnibar.enter.map` (Enter from Map or a pane), each `graph` or `web`. Turnstone ships `web` from a page and `graph` from Map; another host ships its own. The leading suggestion row follows the setting, so what Enter does is the top row. A typed address leads from a page whatever the setting (Claude's reading, not ruled).

Links: area chrome · refines graphshell_synthesis D11 · plans P2 · summary omnibar.enter.page and omnibar.enter.map choose graph or web for plain text

### graphshell_synthesis D19: web search is a preset or a custom template, none by default (2026-12-02)

Mark, 2026-12-02, asked how the web-search provider is chosen, where nothing is sent until one is: "Presets plus custom template". `omnibar.search` chooses None (the default), DuckDuckGo, Brave, Kagi, Startpage, Wikipedia or Custom; Custom reads a URL template with `%s` from `omnibar.search.template`. The preset list is one data table. With None the web row opens Settings and sends nothing.

Links: area chrome · refines graphshell_synthesis D11 · plans P2 · summary omnibar.search picks a preset or a custom %s template; nothing is sent until chosen

### graphshell_synthesis D20: the pill warns on an unencrypted address only (2026-12-02)

Mark, 2026-12-02, asked what the trust mark says while Turnstone holds no certificate facts from its engines, only the scheme and Gemini's pinned-certificate state: "Warn on unencrypted only". `http` and other plaintext schemes show `Not encrypted` beside the address, `https` shows nothing, Gemini shows its pinned state, and local and `mere` addresses show `Local`. A mark for a verified certificate waits on engine certificate facts.

Links: area chrome · refines graphshell_synthesis D10 · plans P2 · summary the pill marks plaintext, Gemini pin state and local addresses, and stays silent for https

### graphshell_synthesis D21: a right-click opens a small context palette at the pointer (2026-12-02)

Mark, 2026-12-02, asked how a right-click on a link offers its commands, and was offered link rows leading the centred palette or a small menu at the pointer: "We’ve already done 2 before, might be something to resurrect. The idea was you could right click and get a small command palette with a search bar, which you could add/remove commands to/from. I still like that context palette idea". A right-click outside Map opens the command set as a small palette at the pointer: a search field, the commands for where it opened, then the kept ones, then recent ones, each keepable and droppable. On a link its rows lead: open in a new tile, copy address, keep. The earlier form is the web port's product menu ([commands.rs](../ports/graphshell/src/web_tree/product/commands.rs)); native Turnstone holds the same `CommandSet`, `CommandChoices` and `MenuSession` behind the centred `>` lane.

Links: area chrome · plans P2 · summary right-click opens a searchable, keepable context palette at the pointer, link rows first on a link

### graphshell_synthesis D22: the Omnibar settings live in pandect (2026-12-02)

Mark, 2026-12-02, asked where the four Omnibar settings of D18 and D19 are stored, where Turnstone's settings are the typed `ApplicationSettings` in Mere's `pandect` and the alternative was a Turnstone-owned file: "In pandect, in Mere". Four optional fields on `ApplicationSettings`; unset means the host's shipped default, so Turnstone ships `web` from a page and `graph` from Map and another host ships its own. Turnstone's Settings page describes and applies them. This rules one edit and push in Mere.

Links: area chrome · refines graphshell_synthesis D18 · refines graphshell_synthesis D19 · plans P2 · summary the four Omnibar settings are optional ApplicationSettings fields in pandect

### graphshell_synthesis D23: the address line opens holding the address, selected (2026-12-02)

Mark, 2026-12-02, asked what the address line holds when it opens from a page, where it opened empty and hid the pill's address: "The address, selected". The Omnibar gains a whole-text selection: typing or Backspace replaces it, an arrow key drops into it for editing, and suggestions stay closed until the text changes.

Links: area chrome · refines graphshell_synthesis D10 · refines graphshell_synthesis D13 · plans P2 · summary Ctrl+L and the pill open the line with the page's address selected

### graphshell_synthesis D24: the browser chords are rebindable (2026-12-02)

Mark, 2026-12-02, asked whether the 13 browser chords stay a fixed table, where `OmnibarConfig.shortcuts` already models rebindable chords for `Ctrl+L` and `Ctrl+K`: "Rebindable, same defaults". The table becomes the default value of a chord config beside the Omnibar shortcuts; a person can rebind or unbind each chord, the shell reads the config, and the Settings page lists them.

Links: area chrome · refines graphshell_synthesis D12 · plans P2 · summary the D12 chords are a config with the built table as its default

### graphshell_synthesis D25: six more labels leave document (2026-12-02)

Mark, 2026-12-02, asked whether the six labels outside D16's table change: "Apply that table". `Document connections` becomes `Page connections`, `Document graph navigation` becomes `Map navigation`, `No arranged documents` becomes `No tiles`, `Search document graph` becomes `Search this map`, `Address or search document graph` becomes `Address or search this map`, and `Unavailable document` becomes `Unavailable page`, across `src`, `tests` and `scenarios` with no aliases.

Links: area chrome · refines graphshell_synthesis D16 · plans P2 · summary six remaining document labels become page, tile and map wording

### graphshell_synthesis D26: the address line holds whatever the pill shows (2026-12-02)

Mark, 2026-12-02, asked when the line opens holding the address, where a headed run found that only a clicked live page counted as a page: after a typed address focus returns to Map, and a tile whose page failed or is not live focuses as a pane, so the pill showed an address and the line opened empty: "Whenever the pill shows one". `Ctrl+L` or a click on the pill opens the line holding the pill's address, selected, from Map, a tile or a live page.

Links: area chrome · refines graphshell_synthesis D23 · plans P2 · summary the address line opens holding the pill's address from any focus

### graphshell_synthesis D27: Enter replaces the page the pill names (2026-12-02)

Mark, 2026-12-02, asked which focus makes Enter navigate the current node in place and take the page default for plain text, where only a clicked live page did and a focused tile and Map both added a node: "Also Map with a node selected". Whenever the pill shows an address, a committed address or web search replaces that node's page with history growing (D13) and plain text takes the page default (D18). Adding a node takes `Ctrl+T` or an empty selection. Focus returns to where the line opened from.

Links: area chrome · refines graphshell_synthesis D13 · refines graphshell_synthesis D18 · plans P2 · summary a committed address replaces the pill's node from Map, a tile or a page

### graphshell_synthesis D28: Cambium's cause cap is a limit the host sets (2026-12-02)

Mark, 2026-12-02, asked how to resolve Cambium recording at most 8 causes per decision, where Settings' pane-wide flush, style, layout and paint records carry one cause per row and the four Omnibar rows took them from 7 to 11, failing two reactive tests that assert zero omissions: "Cap becomes a host-set limit". A Cambium producer carries a cause limit, default 8, that the host sets; the composition queue reads it. Turnstone's Settings pane and frame scope set it to cover what they record, and the tests keep asserting zero omissions. This rules one edit and push in Graphshell.

Links: area diagnostics · plans P2 · summary the reactive cause cap is a per-producer limit a host sets, default 8

### graphshell_synthesis D29: chord rebinds live in a pandect map (2026-12-02)

Mark, 2026-12-02, asked where a person's rebinds of the 13 browser chords live: "A map in pandect". `ApplicationSettings` gains `key_chords`, a map from command id to chord text such as `ctrl+l`; a missing entry means the host's default and an empty one means unbound. The Settings page edits it. This rules one more edit and push in Mere.

Links: area chrome · refines graphshell_synthesis D24 · applies graphshell_synthesis D22 · plans P2 · summary chord rebinds are a command-id to chord-text map on ApplicationSettings

### graphshell_synthesis D30: Keep on a link adds a kept node to Map and opens nothing (2026-12-02)

Mark, 2026-12-02, asked what Keep does on a link, which is not a node yet (the status row calls it a prospective node) while `Action::KeepNode` only marks a node that exists: "Kept node on Map, no tile". The link's page is minted as a node off the page it was on, with the traversal edge, and marked kept. Nothing is fetched and no tile opens until the node is opened; focus and Map's selection stay where they were. The alternatives were a tile opened behind, opening and keeping, and no keep row on links.

Links: area chrome · refines graphshell_synthesis D21 · plans P2 · summary Keep on a link mints a kept node off its page, with no tile and no fetch

### graphshell_synthesis D31: a right-click on Map opens the pointer palette too (2026-12-02)

Mark, 2026-12-02, asked whether Map's right-click, which opened the centred command card on release because a right-press belongs to the canvas, should open the small palette at the pointer: "Pointer palette on Map too". One right-click behaviour everywhere; on Map it still opens on the release the canvas reports as a click, so right-drag select is unchanged. `Ctrl+K` keeps the centred card.

Links: area chrome · refines graphshell_synthesis D21 · plans P2 · summary Map's right-click opens the pointer palette on release

- **D32. MereView renders the graph and Inspect submits through its surface (Mark, 2026-12-02).**

Mark answered “proceed!” to the recommendation to keep MereView as the renderer for this round and expose record actions through Cambium's surface contract. The native Inspector follows the resident or invited record, presents the owner's advertised form, and submits against the identity and revision for which it was opened. The resident or invited graph owner applies its existing validation and permissions. Outcome: refines D4 for record actions.

  Links: area panes · plans graphshell-synthesis P3 · summary MereView renders the graph and Inspect routes record submissions to its owner

- **D33. Desktop mods and invited graphs stay in the default build (Mark, 2026-12-03).**

Mark ruled “Keep both features in the default build and check their actual dependency paths”.
Desktop mod and command-pack hosts supply Wasmtime. Invited graphs acquire peer transport through
`graphshell-host/coop`. The local composition check follows Cargo's resolved paths, including other
callers of a shared crate. The Wasm participant host and the Places service retain their explicit
feature selections. This refines D32 for the invited graph's host dependencies.

  Links: area panes · draws on graphshell-synthesis D32 · plans graphshell-synthesis P3 · summary Desktop mods and invited graphs keep their default dependency paths

- **D34. The Utility Drawer docks by a rule over two settings (Mark, 2026-12-08).**

Mark was asked how the drawer docks, where the plan's `900px` keeps a `580px` Stage only with the Rail off (`536px` with the `44px` Rail on), and chose “Settings: width and Stage floor”. The drawer's width (default `320`) and the Stage floor (default `580`) are optional `ApplicationSettings` fields in pandect, unset meaning the host's default. The drawer docks while `window width - Rail - drawer width >= Stage floor` (900 with the Rail off, 944 with it on) and is an overlay below that. Cambium's `WorkbenchPresentation` carries the pixel width and the overlay; the saved tile tree is not rewritten. This rules one edit and push in Mere.

  Links: area panes · draws on graphshell-synthesis D3 · draws on graphshell-synthesis D22 · plans graphshell-synthesis P2 · summary the drawer docks while the Stage keeps a settable floor, and overlays below it

- **D35. Escape rejects an Ask only when the Ask has focus (Mark, 2026-12-08).**

Mark was asked what Escape does to a pending trust or input prompt, where opening the Omnibar or pressing Escape anywhere rejected a pending Gemini certificate and closed its page (`cancel_smolweb_conversation`), and chose “Escape rejects, only when focused”. Escape with the Ask focused rejects the request. Escape elsewhere, `Ctrl+L` and `Ctrl+K` leave it pending. Closing the tile rejects it. Claude's readings, not ruled: an Ask blocks page input to its own tile only, and several Asks on one tile queue first in, first out with a count.

  Links: area chrome · plans graphshell-synthesis P2 · summary Escape rejects a focused Ask; the Omnibar and Escape elsewhere leave it pending; closing the tile rejects

- **D36. Rename and Place are window Asks; the two status modes become views (Mark, 2026-12-08).**

Mark was asked where `RenameSession`, `Place`, `PlaceStatus` and `PackStatus` go, none of which carries a tile or member id, and chose “Window prompts and status views”. `RenameSession` and `Place` use the Ask component anchored to the window under the bar. `PlaceStatus` and `PackStatus` become read-only rows in Places and Settings. `OmnibarMode` keeps the four recall and command lanes.

  Links: area chrome · draws on graphshell-synthesis D35 · plans graphshell-synthesis P2 · summary rename and Place are window Asks; place and pack status are read-only views

- **D37. The history cutover runs now, with import, and access history syncs (Mark, 2026-12-08).**

Mark was asked how the `AccessRecord` cutover (`H-A`) runs, where native Turnstone has no `AccessRecord` writer, recall and frecency read the `BrowsingTrace/v1` store, and access facets ride the session graph into personal sync and co-op, and chose “Do it now, access syncs”. Native Turnstone writes `AccessRecord`s on navigation, existing trace segments are imported one way, recall and frecency read access history, and access history syncs with the session graph like other facets. `BrowsingTrace/v1` stays readable for import only.

  Links: area trail · plans graphshell-synthesis P5 · summary AccessRecord is the live history writer, old traces import one way, and access history syncs

- **D38. A surface-anchored prompt is an Ask (Mark, 2026-12-08).**

Mark was told that “Sheet” already names the Cambium stylesheet (`cambium_sheet`, `themed_sheet`) and `vector-sheet`'s `SheetLeaf`, was offered Ask, Request strip, Tile notice and Gate, and answered “ask is ok”. A prompt anchored to a tile, pane or window is an *Ask* in code, labels and docs (“the trust Ask”, “an Ask on this tile”).

  Links: area chrome · plans graphshell-synthesis P2 · summary a tile, pane or window prompt is called an Ask

- **D39. Every visit is kept; a node's facet holds the visits to it (Mark, 2026-12-09).**

Mark was asked where a visit lives when its page has no node of its own, since an `AccessRecord` is an access of a graph node and takes the node's current address while D13 and D27 leave a tile's earlier pages without a node, and chose “Every visit kept, nodes get theirs”. Every visit is saved as an `AccessRecord` with its real address in the session's history store, which is the authority recall and frecency read. A node's access facet holds the visits to that node and is the copy that syncs. This rules one `incipit-session` edit in Graphshell so a record keeps the visited address. Claude's readings, not ruled: recall lays access records out as events for Eidetic's existing mint rather than changing Eidetic; a synced-in facet record missing from the authority is copied in at session open.

  Links: area trail · amends graphshell-synthesis D37 · draws on graphshell-synthesis D13 · plans graphshell-synthesis P5 · summary every visit is an AccessRecord in the session's history store; a node's facet holds its own visits and syncs

- **D40. Co-op guests see visits without who or which device (Mark, 2026-12-09).**

Mark was asked what co-op guests see of access history on shared nodes, where each record carries a required persona and device and host writers mark records `LocalOnly`, and chose “Visits, without who or which device”. Access history syncs whole to the person's own devices. A co-op guest receives visit times on shared nodes with persona and device left out.

  Links: area trail · amends graphshell-synthesis D37 · plans graphshell-synthesis P5 · summary own devices get whole access records; co-op guests get visits with persona and device removed

- **D41. Dragging the docked drawer's divider sets Drawer width (Mark, 2026-12-09).**

Mark was asked what dragging the docked drawer's divider does, where the width is a setting and a drag that moved the saved split share had no visible effect, and chose “It sets Drawer width”. A drag writes the Drawer width setting, within its bounds and the Stage floor, so the Settings row and the divider agree.

  Links: area panes · draws on graphshell-synthesis D34 · plans graphshell-synthesis P2 · summary the docked drawer's divider writes the Drawer width setting

- **D42. The overlay drawer reopens from the bar, the palette and chords (Mark, 2026-12-09).**

Mark was asked how the overlay drawer reopens with the Activity Rail off, and was offered a thin edge strip or a setting for one, and chose “Bar buttons, palette and chords”. With the Rail off the bar's `Inspect` and `Trail` buttons, the palette and `Ctrl+H` open the overlay; no strip is drawn.

  Links: area panes · draws on graphshell-synthesis D34 · plans graphshell-synthesis P2 · summary no edge strip; the bar, palette and chords reopen the overlay drawer

- **D43. A visit's device id is the roster's, saved after the first unlock (Mark, 2026-12-10).**

Mark was asked where an `AccessRecord`'s device id comes from, where the roster's device id is random and sealed in custody, Dramatis also derives a separate id from the machine name for SSH grants, and Turnstone held none, and chose “Roster device id, saved after unlock”. Turnstone reads the roster's device id once custody is unlocked and keeps the plain id in its profile, so later visits carry it while custody is locked. Visits written before a device is enrolled carry a placeholder.

  Links: area trail · draws on graphshell-synthesis D37 · plans graphshell-synthesis P5 · summary a visit's device is the roster's device id, kept in the profile after the first unlock

- **D44. Guests receive no visits until a guest view shows them (Mark, 2026-12-10).**

Mark was asked what a co-op guest receives for each visit, where guests get a node's id, address and title today and no guest view displays visits, and chose “Nothing until a guest view shows it”. Co-op data is unchanged. D40 stands as the rule for what a guest may see, and is built with the first guest view that displays visits.

  Links: area trail · amends graphshell-synthesis D40 · plans graphshell-synthesis P5 · summary co-op data carries no visits until a guest view displays them

- **D45. Place status gets a Places pane (Mark, 2026-12-10).**

Mark was asked where Place status lives until a Places view exists, and was offered read-only rows in Settings or keeping the Omnibar mode, and chose “Build a Places pane now”. A Places pane holds Place status, and the `PlaceStatus` Omnibar mode goes, which leaves the four lanes D36 names. What else the pane lists and whether it sits on the Rail are still to be ruled.

  Links: area panes · draws on graphshell-synthesis D36 · plans graphshell-synthesis P2 · summary Place status lives in a Places pane; the Omnibar keeps four modes

- **D46. A graph pane publishes its controls (Mark, 2026-12-10).**

Mark was asked how Arrange reaches a resident or invited graph, and was offered Turnstone calling the graph directly or keeping the pane's own toolbar, and chose “The graph pane publishes its controls”. A graph pane lists its controls through Cambium's surface contract, the way it publishes its record (D4, D7), and the native pane shows and submits them. The inner toolbar goes once its controls are published.

  Links: area panes · draws on graphshell-synthesis D4 · draws on graphshell-synthesis D7 · plans graphshell-synthesis P3 · summary graph panes publish their controls through the surface contract; native panes show and submit them

- **D47. Trail is retired; Overview holds history (Mark, 2026-12-10).**

Mark was asked whether to retire the Trail pane, where Trail lists Recent, This node and Removed and Overview already composes Recent and Removed from the same gathers, and chose “Retire Trail; Overview holds it”. Trail leaves the Rail, the drawer and the palette. Recent and Removed stay Overview sections, this-node history joins them, and a graph pane's kept-page search goes to the Omnibar. Mark also noted that Overview, with the minimap and history together, is the place for a timeline replay; that is an idea, not yet a plan item.

  Links: area panes · amends graphshell-synthesis D3 · plans graphshell-synthesis P3 · summary the Trail pane is retired; Overview holds Recent, This node and Removed, and kept-page search goes to the Omnibar

- **D48. Places opens as a drawer tab with a Rail entry (Mark, 2026-12-10).**

Mark was asked where the Places pane opens, and was offered a Stage view or a pane reached only by command, and chose “Drawer tab, with a Rail entry”. Places opens in the Utility Drawer beside Inspect and Arrange, in the slot Trail leaves, and has a Rail entry. This answers the open question of Places on the Rail; co-op is not part of it.

  Links: area panes · draws on graphshell-synthesis D45 · draws on graphshell-synthesis D3 · plans graphshell-synthesis P2 · summary Places is a Utility Drawer tab with a Rail entry

- **D49. Places holds what the Omnibar mode showed (Mark, 2026-12-10).**

Mark was asked what the Places pane holds at first, and was offered adding the ways in (found, join, advertise) or listing co-op with places, and chose “What the Omnibar mode showed”. The same status rows move over, a founder's revoke rows included. Founding and joining stay the Place Ask.

  Links: area panes · draws on graphshell-synthesis D45 · plans graphshell-synthesis P2 · summary the Places pane starts with the status rows the Omnibar mode showed

- **D50. The paper fallback is one paper and ink pair in Tabard (Mark, 2026-12-10).**

Mark was asked what the paper fallback for unstyled pages is, where the base colour of plain text and bare HTML is inside Genet's own default sheet and Gopher, Gemini and Reader pages already have a warm pair, and chose “One paper and ink pair in Tabard”. Tabard gains a paper and ink pair, and Genet's default for an unstyled page follows it in light and dark. Gopher and Gemini keep their per-site colours. It needs a Tabard and a Genet change, so it is its own plan and not part of this merge.

  Links: area chrome · plans graphshell-synthesis P5 · summary unstyled pages take one Tabard paper and ink pair through Genet's default; a separate plan

- **D51. Visits held while locked are filed where they happened (Mark, 2026-12-10).**

Mark was asked what happens to visits held while custody is locked when the session changes, and was offered dropping them or leaving them to be filed under whichever session is open at unlock, and chose “File them where they happened”. Each held visit remembers its session and is written to that session's history on unlock, even if another session is open by then.

  Links: area trail · draws on graphshell-synthesis D39 · plans graphshell-synthesis P5 · summary a held visit is written to the history of the session it happened in

- **D52. An Ask whose page has no open tile shows as a window Ask (Mark, 2026-12-12).**

Mark was asked where an Ask shows when its page has no open tile (a Titan upload started from Map showed nothing), and was offered opening the page in a tile or a waiting mark in the bar, and chose “Window Ask under the bar”. A protocol input for a node with no tile shows in the band under the bar, as rename and Place do, and the layout stays as it is.

  Links: area chrome · draws on graphshell-synthesis D36 · draws on graphshell-synthesis D35 · plans graphshell-synthesis P2 · summary an Ask for a page with no open tile shows as a window Ask under the bar

- **D53. Overview opens in the drawer, with a setting for the Stage (Mark, 2026-12-12).**

Mark was asked where history and downloads open (`Ctrl+H`, `Ctrl+J`), since retiring Trail made `Ctrl+H` halve the Stage, and was offered keeping Overview on the Stage or a separate History drawer tab, and chose “Overview in the drawer, as a setting”. Overview becomes a Utility Drawer tab by default, and a setting opens it on the Stage instead.

  Links: area panes · amends graphshell-synthesis D3 · draws on graphshell-synthesis D47 · draws on graphshell-synthesis D15 · plans graphshell-synthesis P2 · summary Overview is a drawer tab by default, with a setting to open it on the Stage

- **D54. The narrow bar keeps one Drawer button (Mark, 2026-12-12).**

Mark was asked whether the bar keeps a drawer button at narrow widths, where the compact bar had dropped `Inspect` and `History` exactly where the drawer is an overlay, and was offered the palette and chords only, and chose “One Drawer button”. The compact bar keeps a single button that reopens the overlay drawer at its last tab.

  Links: area chrome · draws on graphshell-synthesis D42 · plans graphshell-synthesis P2 · summary the compact bar keeps one button that reopens the overlay drawer at its last tab

- **D55. Arrange shows only the published controls while a pane publishes them (Mark, 2026-12-12).**

Mark was asked which rows Arrange shows while a graph pane publishes controls, and was offered both with the published group first, and chose “Only the published controls”. While Arrange follows a pane that publishes controls, its own rows for Turnstone's graph are hidden.

  Links: area panes · draws on graphshell-synthesis D46 · plans graphshell-synthesis P3 · summary Arrange hides its own rows while it follows a pane that publishes controls

- **D56. A pane publishes a search and the Omnibar reads it (Mark, 2026-12-13).**

Mark was asked how the Omnibar reaches a pane's kept-page search (D47), and was offered Turnstone reading the resident graph pane's state directly, and chose “Panes publish a search”. Cambium's surface contract gains a search beside records and controls: the pane answers a query with rows and takes the activation back, so any pane can offer one.

  Links: area panes · draws on graphshell-synthesis D47 · draws on graphshell-synthesis D46 · plans graphshell-synthesis P3 · summary a pane publishes a search through Cambium's surface contract and the Omnibar reads it

- **D57. A kept-page hit opens a Read tile marked as a kept copy (Mark, 2026-12-13).**

Mark was asked where a kept-page search hit opens, and was offered the graph pane as now or an Inspect section, and chose “Read tile, marked kept copy”. The kept text opens in a Read tile whose identity bar says it is a kept copy and not the live page.

  Links: area panes · draws on graphshell-synthesis D47 · draws on graphshell-synthesis D9 · plans graphshell-synthesis P3 · summary a kept-page hit opens the kept text in a Read tile marked as a kept copy

- **D58. The keeping controls are published controls in Arrange (Mark, 2026-12-13).**

Mark was asked where the keeping switch, `Refresh` and `Keep this page's text` go, and was offered leaving them in the pane, and chose “Arrange, as published controls”. The pane publishes a toggle and two actions, and Arrange shows them while it follows that pane. `Keep this page's text` acts on the focused node's address.

  Links: area panes · draws on graphshell-synthesis D46 · draws on graphshell-synthesis D55 · plans graphshell-synthesis P3 · summary the keeping switch, Refresh and Keep this page's text are published controls shown in Arrange

- **D59. Follow kept links is its own drawer tab (Mark, 2026-12-13).**

Mark was asked where `Follow kept links` goes, and was offered a `Resource neighborhood` section or leaving it in the pane, and chose “Its own drawer tab”. The link-following view opens as a Utility Drawer tab, summoned from the palette.

  Links: area panes · draws on graphshell-synthesis D47 · draws on graphshell-synthesis D45 · plans graphshell-synthesis P3 · summary Follow kept links opens as its own Utility Drawer tab

- **D60. A pane's search is its own Omnibar lane, opened by a command (Mark, 2026-12-13).**

Mark was asked how the Omnibar shows a pane's published search, and was offered mixing its hits into ordinary suggestions while that pane is in focus, and chose “Its own lane, opened by a command”. `Search kept pages` opens an Omnibar lane that holds only that pane's hits, the way Captured pages and Saved sources work.

  Links: area chrome · draws on graphshell-synthesis D56 · draws on graphshell-synthesis D47 · plans graphshell-synthesis P3 · summary a pane's published search shows as its own Omnibar lane, opened by a command

- **D61. A kept copy tile reads its text again from the resident (Mark, 2026-12-13).**

Mark was asked how a kept copy reopens after a restart, where its text was held for the session only, and was offered leaving the one-line notice or saving the text with the session, and chose “Read it again from the resident”. The tile remembers its graph, page and version, and asks the resident for the text when it reopens. It says so when the resident cannot be reached.

  Links: area panes · draws on graphshell-synthesis D57 · draws on graphshell-synthesis D56 · plans graphshell-synthesis P3 · summary a kept copy tile remembers its graph, page and version and reads its text again from the resident

- **D62. The Regular bar gets the Drawer button and the Tiny bar does not (Mark, 2026-12-13).**

Mark was asked whether the Regular and Tiny bars get the Drawer button the compact bar has, and was offered both or neither, and chose “Regular gets it, Tiny does not”. The Regular bar (540 to 700 px) gains the button, since its drawer can be an overlay. The Tiny bar (under 300 px) keeps `Panes` and leaves the drawer to the palette and chords.

  Links: area chrome · draws on graphshell-synthesis D54 · plans graphshell-synthesis P2 · summary the Regular bar gains the Drawer button and the Tiny bar leaves the drawer to the palette and chords

- **D63. One Overview per space (Mark, 2026-12-13).**

Mark was asked whether a space may hold more than one Overview now that it is a drawer tab, and was offered keeping many, and chose “One per space”. `Show history` and `Show downloads` focus the Overview that is open and scroll it to that section, adding the section if it was hidden. No second Overview opens.

  Links: area panes · draws on graphshell-synthesis D53 · draws on graphshell-synthesis D47 · plans graphshell-synthesis P2 · summary a space holds one Overview, and Show history and Show downloads reveal their section in it

- **D64. A background tab's permission or sign-in Ask waits on its tab with a mark (Mark, 2026-12-13).**

Mark was asked where a permission or sign-in request from a background tab shows, since it was not drawn and could still take typing, and was offered showing it under the bar right away or bringing the asking tab forward, and chose “On its tab, with a waiting mark”. The Ask waits on its tile and shows when that tab comes forward. The tab gets a mark, and a hidden Ask never takes the keys.

  Links: area chrome · draws on graphshell-synthesis D36 · draws on graphshell-synthesis D52 · plans graphshell-synthesis P2 · summary a background tab's permission or sign-in Ask waits on its tab with a mark and never takes the keys while hidden

- **D65. Kept pages are seen headed through the co-op run on the iMac (Mark, 2026-12-13).**

Mark was asked where kept pages get seen in a real window, since the resident graph needs a running Djinn and the Windows machine the branch is built on has no harness that starts one, and was offered a Windows harness for Djinn, a stand-in resident inside the test build, or leaving it unit-tested, and chose “Co-op run on the iMac”. The co-op baseline (`support/graphshell-coop`) is extended to search kept pages, open a kept copy and follow kept links, and runs on iMac-M4. Turnstone windows open on that Mac's screen while it runs.

  Links: area testing · draws on graphshell-synthesis D57 · draws on graphshell-synthesis D61 · plans graphshell-synthesis P3 · summary kept pages, the kept copy and kept links are seen headed by an extended co-op baseline run on the iMac

- **D66. Labelling every node when few are in view is its own switch (Mark, 2026-12-13).**

Mark was asked what labels Map nodes when few are in view, where the branch made every node a caption candidate at or under the label budget and the attention grammar picked above it, and was offered keeping one setting for both jobs or letting the grammar always pick, and chose “Its own switch”. Label every node when few are in view is a Settings switch, on by default. The budget row (default 40) only caps how many captions show at once.

  Links: area panes · plans graphshell-synthesis P5 · summary a Settings switch, on by default, labels every Map node when few are in view, and the label budget only caps captions shown

- **D67. A held visit is copied to its node's facet when the session next opens (Mark, 2026-12-13).**

Mark was asked whether a visit filed at unlock into a session that is not open ever reaches its node's facet, which only an open session writes and which is the copy that syncs, and was offered leaving the facet to visits made while open, and chose “Copy it at next session open”. When the session next opens, visits in its history store that the node facets lack are copied in, so a held visit syncs to other devices.

  Links: area trail · draws on graphshell-synthesis D51 · draws on graphshell-synthesis D39 · plans graphshell-synthesis P3 · summary at session open, visits in the history store that node facets lack are copied into the facets

- **D68. The Activity Rail is on by default (Mark, 2026-12-13).**

Mark was asked what the Activity Rail's default is, where the plan's UI section says on and `ChromeLayout::default()` said off, and was offered on for fresh profiles only or leaving it off, and chose “On by default”. The layout default is on, so a saved layout that lacks the field also gets the Rail. Layout tests follow. The `Show Rail` setting still turns it off.

  Links: area chrome · draws on graphshell-synthesis D42 · plans graphshell-synthesis P2 · summary the Activity Rail shows by default and the Show Rail setting turns it off

- **D69. One responsive row (Mark, 2026-12-13).**

“Keep the app mark left, after any traffic lights, then compass → omnibar → actions → native buttons where present. Hide the mark first under pressure.” Use icons with hover and focus labels and accessible names. Fold actions into labeled overflow, then “Collapse the omnibar to a search/address button that opens the full-width editor. Preserve a visible warning for insecure pages.” This refines D10 and applies D20 at the top and bottom. Window controls stay in the frame.

Recorded on main as D34 the same day; renumbered D69 when main was merged into the synthesis branch on 2026-12-14, which already held D34 to D68.

  Links: area chrome · draws on graphshell-synthesis D10 · draws on graphshell-synthesis D20 · summary protect the location and trust warning before overflowing commands

- **D70. The co-op run waits for the merge (Mark, 2026-12-14).**

Mark was asked how the iMac co-op run gets past the harness's freeze checks, where `freeze.py` requires Graphshell's HEAD to equal the commit Turnstone's lock pins, allows no patched path suppliers and runs cargo itself, and was offered a look-only runner beside the harness or a branch mode in `freeze.py`, and chose “Wait for the merge”. The extended co-op baseline of D65 runs once the branches are on `main` at pinned commits, through the harness as it is. Until then kept pages, the kept copy and kept links stay unit-tested and unseen in a window.

  Links: area testing · amends graphshell-synthesis D65 · plans graphshell-synthesis P3 · summary the extended co-op baseline runs after the merge at pinned commits; no runner or branch mode is built for the branch

### Responsive navigation, 2026-12-13

Done when the primary controls fit one row at 320 and 420 logical pixels, including reserved native space, the displaced commands remain reachable, and resizing an active address edit keeps its buffer and selection. The collapsed control opens the same editor; its warning describes the current page, not the text being typed.

**Future direction, not implemented customization.** Mark expects reordering and docking “at any of the edges” later. The “gold star” is being able to put any command there. Store order by stable command ID, apart from edge and transient overflow. Resolve targets and availability against current context at invocation. A command's changing title, destination or translated label cannot serve as its persistent ID. Keep native controls, drag regions and trust indication outside the customizable command set.

**Reading, not ruled:** browse the same catalog by subject (page, map, tile, media) and filter by operation. Search, shortcuts, palette, context menu and buttons project that catalog; contextual ranking is not a taxonomy. A side dock would use the available length and open the editor inward. Current toolbar placement remains top or bottom.

## Structural diagnosis

`ports/graphshell/src/` carries roughly 120 modules beside Turnstone's `src/`, linked today by four narrow imports (`sheet_theme`, `product::EDITABLE_RELATIONS`, `goal_surface`, and `link_inspection`, plus `graphshell_dramatis_pane`). Three structural splits produced the overlap:

1. **Authority-wrapper coupling (`MereHost<B>` vs. `GraphRuntimePool`).** Reusable graph operations in `../ports/graphshell/src/product.rs`, `query_views.rs`, and `projection_compile.rs` take `&mut GraphshellApp<B>` or `&mut MereHost<B>`, although most of their work operates purely on `&Graph` or `&mut Graph` (`incipit-graph`). Because Turnstone mutates graphs through `App`, `GraphRuntimePool`, and its `Action` spine, Turnstone grew parallel subsets (`../src/scene_state.rs`, `relationship_navigation.rs`, `arrange_pane.rs`, `cambium_pane.rs`).
2. **Opposite Cambium layout models.** `../ports/graphshell/src/web_tree.rs` mounts a single flex tree with a bounded `300px` right `Graph tools` drawer (`TOOLS_DOCK_MIN_WIDTH = 900`, collapsing to an overlay below `900px` so the canvas keeps at least `600px`) and ~12 vertical disclosures. Turnstone mounts a multi-surface `workbench::Workspace` where auxiliary tools default to `PlacementPolicy::BesideFocused` (halving stage width repeatedly without a minimum-width guard), while `ChromeSurfaces` floats absolute menus, omnibar modes, and cards above a crowded `36px` bar.
3. **Sealed resident sub-app (`publishes: NONE`).** In [src/panes/registry.rs](../src/panes/registry.rs), `turnstone.resident-graph` and `turnstone.invited-graph` mount `MereView` with `publishes: NONE`, keeping `MereView`'s own inner toolbar, layout buttons, `Kept pages`, `Co-op` slab, and `104px` detail strip instead of driving Turnstone's `Inspect`, `Arrange`, and `Trail` panes through `ContextIndex`.

**Synthesis rule:** Never keep two implementations of the same capability across `src/` and `ports/graphshell/src/`. Pure `&Graph` / `GraphDelta` operations and host-neutral Cambium views move into `graphshell/host/` alongside `cambium`, `cartography`, `incipit`, `mere-view`, and `mere-overmap`; product shell composition lives once in `turnstone`; and `ports/graphshell/web` narrows to a thin Wasm viewer and browser-extension mount over those shared crates.

## Deduplication matrix

| Aspect | Surviving base | Harvested from the counterpart | Retired after parity |
| --- | --- | --- | --- |
| Workspace layout and tool stations | Turnstone `workbench::Workspace` (`OuterWorkspace`) in [src/pane.rs](../src/pane.rs) for center Stage splits, multi-window lenses, and live apertures. | Bounded right Utility Drawer (`320px` docked at `>= 900px`, overlay below `900px`) and `.forme-drop-cue` split/stack drop previews from [ports/graphshell/src/web_tree.rs](../ports/graphshell/src/web_tree.rs). | Defaulting auxiliary panes (`Inspect`, `Trail`, `Gloss`, `Arrange`) to 50/50 stage splits; `src/panes/legacy_bridge.rs` and `blueprint.rs` shims once migrated. |
| Top chrome, scope nav, and command dispatch | Turnstone `ChromeSurfaces`, `cambium::scope_navigation`, `CommandCatalog` (`>` lane), and `ActivityRail` ([src/chrome_view/append_window_navigation.rs](../src/chrome_view/append_window_navigation.rs)). | Responsive popup/input clamping from `web_tree`; moving chrome-placement toggles out of primary menus into `Settings`. | `web_tree/{controls, navigation, location, scope_navigation}.rs`; non-navigation modal variants of `OmnibarMode`. |
| Prompts, trust gates, and protocol forms | Asks (D38) generalizing `DecisionCard` in [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs) per tile or pane. | Inline validation and stale-revision refusal clarity from `ports/graphshell` action forms and `chirograph` JSON-Schema forms. | `OmnibarMode::{SmolwebInput, SmolwebSubmission, MicronForm, SmolwebSubmissionResult, GeminiIdentity, GeminiTrust, Place, RenameSession}` hijacking the address bar. |
| Focus cards and selection previews | `cambium::focus_card_with_body` + [src/focus_card.rs](../src/focus_card.rs) + Scenograph context recipes. | Occurrence-scoped selection durability and multi-card paging cues from `web_tree/focus_card.rs`. | `ports/graphshell/src/web_tree/focus_card.rs`. |
| Reading surfaces and document tiling | Turnstone `workbench_pane` + `reading_view` + `pelt-core` multi-engine (`genet.livery`, `genet.reader`, `scry`, `weld`, `servo`, `smolweb`). | Visual drag-to-tile split/stack drop targets from `web_tree/forme.rs`; persistent Tile Identity Bar (`[emblem] Title · host`) even when single-tabbed. | `ports/graphshell/src/web_tree/{forme, reading}.rs` for product editing once `T4` viewer routes mount shared Cambium components. |
| Graph manifest (`Roster`) | Turnstone `RosterPane` (`cambium::data_grid` + `ProjectionTable` in [src/cambium_pane.rs](../src/cambium_pane.rs)) with viewport-proportional column widths. | `graphshell/host/crates/incipit/src/roster.rs` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`) plus `field_inspection.rs`, `web_tree/grouping.rs`, `query_views.rs`, and `promoted_links.rs`. | Stub `"has no gatherer yet"` tabs in `cambium_pane.rs`; fixed `240 + 360` px grid columns on live viewports; duplicate `web_tree/field_inspection.rs` and `web_tree/query_view.rs` wrappers. |
| Arrangement, physics, and scene studio (`Arrange`) | Turnstone `ArrangePane` (`cambium::setting_row` over typed specs in [src/arrange_pane.rs](../src/arrange_pane.rs)). | `web_tree/backdrop.rs`, `dynamics_inspection.rs`, `projection_compile.rs`, `projection_compare.rs`, and `projection/{crystal, partition_zoom, contexts, scene_marks}.rs`. | Separate `web_tree/physics.rs` and `speed.rs` trees once shared Cambium physics sections cover both hosts. |
| Resident and co-op graphs (`Chirograph` / `Djinn`) | Native Turnstone `Map` + `Inspect` + `Arrange` + `Trail` over a `Chirograph` / `MereRouteSession` adapter publishing `GRAPH \| MEMBER` to `ContextIndex`. | `PortableCardV1` detail rows, `chirograph` JSON-Schema `Record actions` forms, and `coop::OwnerPanel` / `Invited graph` handshake from [src/resident_graph.rs](../src/resident_graph.rs). | Mounting `MereView`'s inner toolbar, layout buttons, and `104px` detail slab inside Turnstone (`mere-view` stays a CLI/host test fixture in `graphshell/host`). |
| Capture, history, and goal traversal (`Keep` + `Trail`) | Eidetic `capture` (sealed bytes/claims) + `incipit_session::access::AccessRecord` and `graphshell_rdf_trail` (`H-A`). | `goal_surface` and `link_inspection` lifted across local and resident graphs; `ports/graphshell/src/capture.rs` retained solely as the Companion extension batch-intake adapter writing `AccessRecord`s. | `BrowsingTrace/v1` as a live parallel history store (keep import-only migration); resident-only lock-in of `goal_surface`. |
| Theme and stylesheet pipeline (`Tabard`) | Turnstone `ApplicationSettingsProvider` + `LiveSettingsHandle` + `themed_sheet` ([src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs)). | `ports/graphshell/src/appearance.rs` CSS-role fallback and custom-mode resolution rules merged into `tabard` / `cambium` where missing. | Static `cambium_shell_sheet()` on live `Roster`/`Inspector`/`Arrange` panes; hardcoded dark RGBs in `ui.rs`; `ports/graphshell/src/appearance.rs`. |
| Djot guest blocks and Alembic workshop | `block_pane.rs` + `block_editing.rs` (`PaneHost` trait lifted to `graphshell/host`) for Djot blocks; [src/alembic_workshop.rs](../src/alembic_workshop.rs) for Alembic. | `woodshed_passage` block integration, `vector-sheet` `SheetLeaf` painting in Turnstone's Djot lane, and any missing sealed-epoch lease test from `GraphshellWorkshop`. | Standalone `graphshell-alembic` binary and `ports/graphshell/src/alembic_workshop.rs`. |

## Module disposition for `ports/graphshell`

1. **Promote to `graphshell/host/` (pure `&Graph` / `&mut Graph` ops and shared Cambium views):**
   - `product.rs` (pure `&Graph` / `GraphDelta` product ops, relation labels, and facet/codicil helpers split from `MereHost` callers)
   - `field_inspection.rs`, `access_inspection.rs`, `link_inspection.rs`, `promoted_links.rs`, `responsive_links.rs`
   - `query_views.rs` (pure `&mut Graph` half alongside `mere-view/query`)
   - `sheet_theme.rs`, `block_editing.rs`, `block_pane.rs`, and `ports/graphshell/blocks`
   - `projection_compile.rs`, `projection_compare.rs`, `projection_dynamics_compare.rs`, `projection_save.rs`, `node_presentation.rs`, `presentation_binding.rs`
   - `ports/graphshell/dramatis-pane` (`graphshell-dramatis-pane` -> `graphshell/host/crates/cambium/dramatis-pane`)
2. **Absorb into `src/` (native Turnstone panes and workflows):**
   - `goal_surface` UI integration across local and resident `Trail` / `Resource neighborhood`
   - `web_tree/backdrop.rs`, `web_tree/dynamics_inspection.rs`, and `web_tree/product/projection/*` into `ArrangePane`
   - `web_tree/grouping.rs` into `RosterPane` (`Subgraphs`, D5)
   - `transfer.rs` and `transfer_endpoint.rs` into Turnstone's Sync & Sharing surface
   - `moot_resources.rs`, `practice_workspace.rs`, `practice_disclosure.rs`, `capsule_applet.rs`, and `distillery_w1.rs` as on-demand `SurfaceProvider` panes publishing `ContextIndex` targets
3. **Keep in `ports/graphshell/web/` (web presenter and browser extension):**
   - `viewer.js` / `mount.js` + `graphshell-physics-worker` (`<= 3.50 MiB` gzip WebGL2 read-only presenter, `T5`/`T7`)
   - `web/extension` (`Turnstone Companion` Firefox/Chromium add-on + `capture.rs` / `browser_storage.rs` intake adapter, `H5r`)
4. **Retire after parity gates:**
   - `ports/graphshell/src/alembic_workshop.rs`, `mere_host_alembic.rs`, and `src/bin/graphshell_alembic.rs`
   - duplicate `web_tree/{focus_card, scope_navigation, controls, location, navigation, reading, forme, appearance}.rs`

## Unified UI specification

1. **Top Chrome Bar (`38px`, three zones):**
   - **Left:** Stone mark (session/window menu), `[< ^/v >]` 2D scope/history cluster, and `Reload/Stop`.
   - **Center:** Centered Address Pill showing the focused tile's address (D10; `max-width: 560px`, flanked by unobstructed `app-region: drag` strips). Activating it or pressing `Ctrl/Cmd+L` anchors the Omnibar popup directly to the pill (`min(CARD_W, win.w - 16px)`), never showing two overlapping address inputs.
   - **Right:** Active-member quick actions (`Keep/Kept`, `Related` popover, contextual media pill) and native-metric window controls. Workspace tool toggles move to the Activity Rail.
2. **Activity Rail (`44px` left, default on, collapsible):**
   - **Stage views:** `Map`, `Read`, `Roster`, `Overmap`.
   - **Utility Drawer tabs:** `Inspect`, `Arrange`, `Places`, `Resource neighborhood` (D3, D47, D48).
   - **Footer:** `Settings` and `Djinn / Custody` lock state.
3. **Primary Stage (`workbench::Workspace`):**
   - Hosts spatial canvases (`Map`, `Overmap`), live document tiles (`Read`), full-table `Roster`, `Shared document` / `Block` authoring, and `Compare` views.
   - Every `Read` tile displays a persistent Tile Identity Bar (`[emblem] Title · host  [Aa] [Find] [x]`) and a warm-neutral default paper/ink fallback for unstyled `genet.livery` documents.
4. **Utility Drawer (`320px` right station):**
   - Auxiliary tools (`Inspect`, `Arrange`, `Places`, `Relationships`, `Resource neighborhood`) open as tabs in one Utility Drawer instead of halving Stage width.
   - The drawer docks beside the Stage while the Stage keeps its floor (`window width - Rail - drawer width >= Stage floor`; width `320` and floor `580` are settings, D34), which is 900 with the Rail off and 944 with it on; below that it slides over the Stage as a dismissible overlay. Dragging a tab onto the Stage with `.forme-drop-cue` promotes it to a Stage split or Lens window.
5. **Asks (D38):**
   - Protocol inputs (`SmolwebInput`, `MicronForm`), trust/identity ceremonies (`GeminiTrust`, `GeminiIdentity`), permissions, and HTTP auth mount at the top of the requesting tile or pane rather than taking over `OmnibarMode`. A prompt with no tile (`RenameSession`, `Place`) is a window Ask under the bar (D36).
   - Escape rejects an Ask only when the Ask has focus; the Omnibar and Escape elsewhere leave it pending, and closing the tile rejects it (D35).
6. **Information and theme hygiene:**
   - **Canonical user-facing names** (preserving existing serialized kind tags; no action aliases, D8): `Map`, `Read`, `Overview`, `Roster`, `Inspect`, `Arrange`, `Places`, `Overmap`, `Settings`. `PaneContent::Registered` always resolves human display names instead of raw `turnstone.*` identifiers.
   - **Progressive provenance:** human labels, domains, timestamps, and verification/audience badges show first; raw UUIDs, `ni:///sha-256`, `blake3`, `mere://saved-source/sealed-v1/...` URIs, raw JSON, and `: none` Inspector rows collapse behind `Evidence & Digests` / `Show empty fields`.
   - **Density-adaptive canvas labels:** show truncated single-line labels under all visible nodes when `<= 40` nodes are in view, culling by priority/focus only on bounding-box collision.
   - **Complete Tabard token discipline:** zero hardcoded dark RGBs in chrome sheets, live `cambium_sheet(&appearance)` across every Cambium pane, consistent `10px 14px` container padding and `6px` control-row gaps, and distinct `Primary`, `Neutral`, and `Destructive` button treatments.
7. **Browser basics (D9–D12):** what a person needs to browse, each with one home.
   - **Words:** a *page* is mounted in a *tile*; a *tab* is the handle a tile may show (D9).
   - **Address:** the centre pill shows the focused tile's address and edits it in place (`Ctrl+L`); the bottom row shows a hovered link's target and load status (D10).
   - **Search:** the Omnibar orders suggestions by the surface that held focus, and what Enter does with plain text is a setting the mere carries: web search from a tile in a Turnstone mere, the mere's own graph elsewhere, through a provider chosen in `Settings` (D11).
   - **Navigation:** Back, Forward and `Reload/Stop` stay in the bar at every width; `Keep` is the bookmark and `Overview` holds the history (`Ctrl+H`, D47).
   - **Tiles:** `Ctrl+T` new, `Ctrl+W` close, `Ctrl+Tab` next, `Ctrl+Shift+T` reopen, `Ctrl+N` new window (D12).
   - **Links:** a right-click on a link offers open in a new tile, copy address and keep; elsewhere on a page it offers the page's commands.
   - **Downloads:** an indicator in the bar while one runs, and `Ctrl+J`.
   - **Trust:** the pill carries the connection's state beside the address.

## Phases and done-conditions

### P0. Lift shared graph and view modules into `graphshell/host`
Extract pure `&Graph` / `&mut Graph` (`GraphDelta`) operations and host-neutral Cambium views out of `ports/graphshell/src/` into existing `graphshell/host/` crates (D6).
- **Built so far:** `sheet-leaf::surface_theme`, `incipit::relations`, `graphshell-host::{access_inspection, field_inspection, link_inspection, goal_surface}`, and `graphshell-dramatis-pane` lifted (`graphshell` `5080254c`); root `turnstone` Cargo dependency on `ports/graphshell` removed (`178feea3`).
- **Still owed:** lift the remaining pure `&Graph` / `&mut Graph` halves into `incipit` or `graphshell-host` and Cambium views beside `cambium` (D6):
  1. `ports/graphshell/src/product.rs` pure graph/facet/codicil helpers (`add_address` and Pure-`&Graph` product reads split from `ProductHost` / `MereHost`).
  2. `ports/graphshell/src/promoted_links.rs` (`PromotedLinkInspection`, `LinkDrift`, `WriteCorrelation`, and pure `&Graph` comparison reads split from `GraphshellApp<B>` journal writes).
  3. `ports/graphshell/src/query_views.rs` (`save_with_access`, `QueryFreezeCorrelation`, and projection link-mark helpers over `&mut Graph`, alongside `mere_view::query` which already lives in `graphshell/host`).
  4. `ports/graphshell/src/{projection_compile, projection_compare, projection_dynamics_compare, projection_save, node_presentation, presentation_binding}.rs` so `ArrangePane` (P4) and `ports/graphshell/web` call one implementation.
  5. `ports/graphshell/src/{block_editing, block_pane}.rs` and `ports/graphshell/blocks` beside `cambium` (subject to the P5 `knot-document` vs. `block_pane` question below).
- **Done when:** the root `turnstone` package has zero Cargo dependency on `ports/graphshell`, both `turnstone` and `ports/graphshell/web` build and pass tests against `graphshell/host`, and `GraphRuntimePool` and `MereHost` call the same lifted functions with duplicate copies deleted from `ports/graphshell/src/`.

### P1. Stylesheet, vocabulary, and layout papercut consolidation
Route Turnstone Cambium panes (`Roster`, `Inspector`, `Arrange`, `Settings`) through live Tabard tokens, remove hardcoded dark RGBs in chrome sheets, add container padding, button-row gaps, and destructive button styling, fix `PaneContent::Registered` human display-name lookup, add clean `.frisket-tabbar` header separation, clamp `Omnibar` and `DecisionCard` widths to `win.w - 16.0`, fix merged-toolbar `ChromeMenu` height math, and make `Roster` grid columns viewport-responsive.
- **Done when:** unit tests verify human pane labels (`Settings`, `Arrange`) while preserving `turnstone.*` tags, narrow (`720px`) and wide (`1440px`) chrome layouts clamp `Omnibar`, `DecisionCard`, and `ChromeMenu` within the window without clipping, `Roster` scales column widths cleanly across narrow and wide viewports, and live light/dark Tabard tokens cover chrome and Cambium panes with workspace `cargo test`, `cargo clippy`, and `house` checks green. Landed 2026-12-01 (`5babec59`).

### P2. Stage + Utility Drawer architecture and Omnibar de-modalization
Add the bounded `Utility Drawer` station (`320px` docked while the Stage keeps its `580px` floor, overlay below, both settings per D34, tear-outable with `.forme-drop-cue` previews), enable the `ActivityRail` and 3-zone Top Chrome Bar, rename `Gloss` to `Overview` across UI labels and `.scn` scripts (D8), move chrome-placement toggles into `Settings`, and migrate protocol/trust/rename prompts out of `OmnibarMode` into Asks (D35, D36, D38).
- **Built so far:** `PlacementPolicy::UtilityDrawer` declared on the four registry entries (`Inspect`, `Arrange`, `Trail`, `Resource neighborhood`; D3) stacking into one right-hand `TabStack` (`DRAWER_STAGE_SHARE = 0.70`); `ActivityRail` gained `Roster`, `Overmap`, `Arrange`, and `Settings` triggers (`5d40c3e6`, `79ab852b`).
- **Still owed:**
  1. **Bounded `320px` dock & `< 900px` overlay:** replace the proportional `0.70 / 0.30` split with the D34 rule through Cambium's `WorkbenchPresentation` (drawer width and Stage floor from pandect, a dismissible multi-tab overlay below the dock point), plus `.forme-drop-cue` drag-to-Stage tear-out previews.
  2. **3-zone Top Chrome Bar, `Overview` vocabulary (D8), & placement settings:** center the bounded `560px` Address/Scope Pill with flanking `app-region: drag` strips (suppressing dual overlapping inputs when Omnibar opens), retire workspace tool toggles from the top bar in favor of `ActivityRail`, move `Toolbar at bottom` and tab-edge placement toggles into `Settings`.
  3. **`OmnibarMode` de-modalization ([src/ui/omnibar_mode.rs](../src/ui/omnibar_mode.rs)):** migrate protocol and trust ceremonies (`SmolwebInput`, `SmolwebSubmission`, `MicronForm`, `SmolwebSubmissionResult`, `GeminiIdentity`, `GeminiTrust`) into tile Asks generalizing `DecisionCard`; `RenameSession` and `Place` into window Asks and `PlaceStatus` and `PackStatus` into read-only rows in Places and Settings (D36).
  4. **Browser basics (Unified UI §7; D9–D12):** page/tile/tab wording across bar, menus and palette; the address in the pill; focus-ordered Omnibar suggestions with a per-mere default Enter action and a web-search provider setting; the conventional chords from one table; `Reload/Stop` and `Keep` kept at compact width; a link context menu; a downloads indicator; a connection-state mark.
- **Done when:** summoning the D3 drawer tools tabs them inside a `320px` Utility Drawer without shrinking Stage width below its floor, resizing below the dock point (D34) switches the drawer to an overlay cleanly, `Overview` replaces `Gloss` in UI labels and `.scn` runs, `OmnibarMode` retains only navigation/search/command lanes, Gemini trust / Smolweb input prompts survive tab switches and an opened Omnibar as tile Asks (D35), and a person can open an address, search, go back, open a link in a new tile, close and reopen a tile, keep a page and find a download from the bar and the D12 chords alone at `1024px` and `1440px`.

### P3. Dissolve `MereView` resident and co-op box into Turnstone's spine
Publish `GRAPH` and `MEMBER` plus the focused record through Cambium's surface contract into `ContextIndex` (D1, D4, D7); render `PortableCardV1` fields and `chirograph` JSON-Schema `Record actions` in native `Inspect`, route layout selection through `Arrange`, connect kept-page search to `Trail`, and unify the Sharing/Custody controls (*Local* · *Personal Sync* · *Invited Co-op* · *Place*).
- **Built so far:** `cambium::SurfaceRecord` and `RetainedSurfaceSession::published_record` landed in `graphshell` (`10a0a051`; D4, D7), with Turnstone's `ContextIndex::publish_record` / `resolve_record` + [src/resident_graph/record.rs](../src/resident_graph/record.rs) cut landed (`9fb5f022`): `ExternalRecordMirror` and `context_mirror.rs` are deleted and `Inspect` reads the followed pane's record (D1).
- **Record actions.** Native `Inspect` renders the offers from the followed resident or invited record. The graph owner validates the submitted form against its target and revision. The Windows scenarios exercised resident Open, invited Rename, stale drafts and revocation. [Native acceptance](2026-12-02_browser_graph_actions_plan.md#native-acceptance)
- **Kept pages (D56 to D60, built 2026-12-13).** The search is an Omnibar lane, a hit opens a kept copy tile, the keeping controls are in `Arrange`, and `goal_surface` traversal is the `Kept links` drawer tab. See Progress.
- **Still owed.** Unify *Local* · *Personal Sync* · *Invited Co-op* · *Place* controls, and remove what is left of the inner `.resident-graph-toolbar` (`Graph history`, the co-op toggle, `Record actions`; the `104px` slab is gone).
- **Done when:** `mere://resident/<domain>` and `Invited graph` drive native `Inspect` (including `Record actions` submission and stale-revision refusal), and `Arrange` through `ContextIndex` (D1, D4, D7; Trail's part went to Overview and the Omnibar, D47) without `ExternalRecordMirror` and without `MereView`'s inner toolbar or `104px` detail slab, and N1/N2 resident and co-op scenarios pass.

### P4. Populate `Roster` and `Arrange` from shared Graphshell modules
Wire `incipit::roster` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`), `field_inspection`, folds/subgraphs (D5), `query_views`, and `promoted_links` into `RosterPane` (`Nodes`, `Links`, `Subgraphs`, `Fields`, `Table`/`Query`), and wire `sceno-backdrops`, `dynamics_inspection`, `projection_compile` / `projection_compare`, and `crystal` / `partition_zoom` / `contexts` into `ArrangePane`.
- **Built so far:** `Links` and `Fields` tabs populated via `incipit::roster::{build_link_rows, build_field_rows}` and `graphshell_host::field_inspection::field_roster` over one shared grid helper (`9975bec9`, `79ab852b`); tab renamed to `Subgraphs` (`d6218e98`); active-fields summary line added to `ArrangePane`.
- **Still owed:**
  1. **`Subgraphs` tab (D2, D5):** populate the first section from folds (see Finding and Open question on `Canvas::fold_records()` vs. `scenomise::host_dataset::folds::FoldViewState`), and wire the second section through `incipit::roster::build_subgraph_rows` once Turnstone holds `GraphTree` `SubgraphRef`s.
  2. **`Query` surface, `promoted_links`, & natural column sorting in `Roster`:** implement header-click column sorting across `Nodes`, `Links`, `Subgraphs`, and `Fields` (currently inert `|_state, _col| {}`), surface `promoted_links` inspection/drift on link rows, and mount `mere_view::query` + lifted `query_views` (save, freeze, projection marks).
  3. **Full `ArrangePane` controls:** wire `sceno-backdrops` (`web_tree/backdrop.rs`), live `dynamics_inspection` force/pace/eligibility readouts, `projection_compile` / `projection_compare`, and `crystal` / `partition_zoom` / `contexts` / `scene_marks` controls into `ArrangePane`.
- **Done when:** all `Roster` tabs (`Nodes`, `Links`, `Subgraphs`, `Fields`, and `Query`/`Table`) render live graph data with working column sorting and zero horizontal clipping across `320px`–`1200px`, and `Arrange` applies backdrops, context rules, Crystal/Partition zoom, and live dynamics/refusal readouts.

### P5. Progressive provenance, canvas/tile legibility, and Djot guest blocks
Render sealed citations and saved-source links as human provenance chips with expandable `Evidence & Digests` disclosures, hide `: none` Inspector rows behind `Show empty fields`, enable density-adaptive canvas labels (`<= 40` visible nodes), add persistent Tile Identity Bars and warm paper fallback in `Read`, mount `block_pane` (`vector-sheet`, `block-adapter`, `woodshed_passage`) in Turnstone's Djot lane, and complete `AccessRecord` chronology unification (`H-A`).
- **Built so far:** `InspectorPane` collapses secondary `: none` rows behind `"Show N empty fields"` (`aria-expanded`) while keeping empty-state `"Focused node"` / `"Content state"` visible (`dbaa31d9`).
- **Still owed:**
  1. **Human provenance chips & `Evidence & Digests` disclosure:** format sealed citations ([src/shell/reader_note_citations.rs](../src/shell/reader_note_citations.rs)), `mere://saved-source/sealed-v1/...` links, and raw digests (`ni:///sha-256`, `blake3`, UUIDs) across reader, Knot notes, and Inspector as human provenance chips (`title · host · timestamp · badge`) with digests collapsed behind `Evidence & Digests` + one-click citation copy.
  2. **Density-adaptive `Map` node labels:** built 2026-12-10 (see Progress). Left: labels scale with the node's zoom, so a zoomed-out Map shows them very small.
  3. **Persistent Tile Identity Bars & warm paper fallback in `Read`:** replace bare singleton headers in `WorkbenchPane` with persistent `[emblem] Title · host  [Aa] [Find] [×]` identity bars (updating `singleton_cells_hide_strips_and_keep_one_header_close_per_reading` to the new contract) and supply a warm-neutral paper/ink fallback for unstyled `genet.livery` pages. The paper fallback is its own work (D50), filed 2026-12-14 as two plans with every fork ruled: Cambium's `design_docs/cambium_docs/implementation_strategy/2026-12-10_paper_fallback_plan.md` (Tabard, Reader, Turnstone's wiring and two Appearance rows; `cambium:paper-fallback D1` to `D16`) and Genet's `design_docs/2026-12-14_page_defaults_plan.md` (the page engine's half, which lands first). The paper is the theme's surface colour, so it is warm only under a warm theme. Neither is part of this merge; the Turnstone phase lands on main and is merged into this branch.
  4. **Djot guest blocks (`vector-sheet`, `block-adapter`, `woodshed_passage`):** integrate lifted guest-block editing and `SheetLeaf` rendering with Turnstone's Djot authoring path (see Open question on `knot_document` integration vs. standalone `block_pane`).
  5. **`AccessRecord` chronology cutover (`H-A`):** make `incipit_session::access::AccessRecord` / `graphshell_rdf_trail` the sole live chronology writer, feed `trail_memory` recall minting (`src/trail_memory/recall_index_mint.rs`) without writing new live `BrowsingTrace/v1` segments, and retain `BrowsingTrace/v1` strictly for legacy import.
- **Done when:** reader/note citations display human provenance chips with digests collapsed by default, a 15-node `Map` labels every non-overlapping node, split and singleton `Read` tiles display per-tile identity bars and paper fallback, native Turnstone edits and previews a Djot guest block, and `BrowsingTrace/v1` is import-only.

#### P5 document actions (2026-12-13, in progress)

Receive `mere/design_docs/mere_docs/implementation_strategy/2026-12-12_document_checkpoints_plan.md` P1–P5
and Graphshell engine binding E6. Offer Save, Keep version, inspect, edit from
history, restore and the two export choices through the document owner.
Match the tile and Inspector to one retained revision. Distinguish unavailable
bodies from a lost binding and a saved file from successful retention.

Under D6–D8 label a digest-only observation separately from a kept version
that needs fetching. In the Inspector, distinguish recorded interpretations
from current evaluations. Restore the document and its own facets together
through E6. Show incoming, outgoing and passage differences in a separate
review. Test an external edit during review, a removed incoming link and
restart during restore. A new link or changed neighbor is never overwritten
merely because the old value is in the historical Inspector.

Under D9–D12 keep open observational. Share the first accepted edit's
identity across showings. Save As creates a descendant; Export file does
not. Show pending retention only after durable capture, and distinguish it
from completion and failure. Test immediate exit, restart and late results
after navigation. Keep manual versions outside automatic thinning. Expose
the domain's thinning and interpretation settings, per-user overrides and
explicit additions. A later change of settings cannot change a pending job. An
explicit Keep before editing establishes identity without a source write.

D13–D16: show held proposals on the person's paired devices and revalidate
before applying once. Keep the queue out of shared document history. A grant
to current group content does not automatically unlock earlier versions.
Present native effect declarations without transferring consent. Offer
RDF export of a disclosed kept selection separately from source or bundle
export. Reopen on a fresh host and verify named graph scope, a passage join,
two asserters and independent withdrawal. Reject a lossy format choice;
the existing workspace trail receipt does not qualify this new path.

D17–D22: follow proven moves and ask about ambiguous history. If the
native write succeeds at retention quota, show “Saved, version not kept”
and recovery, not a pending upload. Show the affected claimant on release.
Exercise equal and opposing decisions from offline devices, including
reconciliation after an edit has landed. Use the domain's configurable
trigger and thinning defaults; a dirty close captures without writing the
file. Retain completed signature checks and passage resolutions as evidence
by default, with lexical lookups only on request.

Align both address selection and surface admission for local Djot and
Markdown. Retire `.knot` and its MIME routes with explicit refusal. Keep
application and action identities separate from file type. This does not
decide the guest-block host question below. Replace the old `field.knot`
scenario with a native fixture and actual native effect dispatch; changing
the extension alone misses parser and dispatch differences.

**Done when:** exercise both formats through real local tiles on the pinned
dependencies. Verify exact saved bytes, dirty checkpoint and base after
restart, rejection of stale completions, independent historical Inspector
and safe return to live. Require actual included and evaluated output with
consent, denial without execution, and a legacy file left untouched.

### P6. Shrink `ports/graphshell` to thin web presenter and Companion extension
Retire `ports/graphshell/src/alembic_workshop.rs`, `src/bin/graphshell_alembic.rs`, remaining superseded native desktop binaries, and the duplicated `web_tree` chrome/panel modules superseded by `graphshell/host`, leaving `ports/graphshell/web` as the WebGL2 site viewer (`T7`) and `Turnstone Companion` extension (`H5r`).
- **Built so far:** retired `ports/graphshell/src/alembic_workshop.rs`, `src/bin/graphshell_alembic.rs`, `tests/alembic_workshop_process.rs`, and their `line-ceiling.toml` exemptions (`dbaa31d9`); `web_gpu.rs` and `component.html` were already absent upstream.
- **Still owed:**
  1. **Retire superseded native desktop binaries in `ports/graphshell/src/bin/`:** remove `graphshell_coop.rs` and standalone GUI fixture bins (`goal_surface_host.rs`, `moot_resources_host.rs`, `g1_receipt.rs`, `g4_sessions.rs`, `personae_vault.rs`) once P3/P4 parity holds, and settle the home of the headless protocol peer/probe binaries (see Open questions).
  2. **Retire duplicate `web_tree` modules (`ports/graphshell/src/web_tree/`):** delete `focus_card.rs`, `scope_navigation.rs`, `controls.rs`, `location.rs`, `navigation.rs`, `reading.rs`, `forme.rs`, `appearance.rs`, `field_inspection.rs`, `link_inspection.rs`, `promoted_links.rs`, `query_view.rs`, `physics.rs`, and `speed.rs` once the `T4` viewer routes mount shared `graphshell/host` components.
  3. **Verify web presenter & extension gates:** verify `test_viewer_budget.py` stays `<= 3.50 MiB` gzip (`T7`) and `Turnstone Companion` passes its native-messaging check against Djinn (`H5r`).
- **Done when:** `ports/graphshell` contains no native desktop GUI binaries and no duplicate focus-card, scope-nav, forme, inspection, physics, or alembic implementations, `test_viewer_budget.py` stays `<= 3.50 MiB` gzip, and `Turnstone Companion` passes its native-messaging check against Djinn.

## Open questions

- **P2 — the branch's bar rulings inside the responsive row (D69, D54, D62):** the row has icons only, and the Drawer and `Show history` buttons borrow the Inspect and Trail glyphs. Give each its own glyph, or drop one? And do the address zone's drag strips stay at all, now that the whole merged bar drags the window and D69 protects the location first? Built for now: strips only while no command is displaced.
- **P2 — a decision Ask with no tile (D52):** web permission and sign-in Asks need buttons and fields the window band does not draw. Build them into the band, or leave decisions tile-only, since a web page with no tile rarely asks? Found 2026-12-13 by reading the code, not yet shown by a test: a decision Ask opens on `AskAnchor::Tile(node)` whether or not a tile shows the node, a band is drawn only for a stack's front tab (`cell.active_member()`), and `open_ask` gives the keys to a new Ask when no other holds them and the address line is closed. So a request from a background tab, or from a page with no tile, is not drawn and can still take typed keys until Escape. The background tab case is ruled (D64). The page with no tile is still open, and whether a live web page can exist with no tile at all is not yet established.
- **D43 — which id is the device's:** on the machine that holds the seed, the roster record's id and `local-device.json`'s id differ; asked as RD-D1 in Dramatis's `2026-12-10_roster_device_id_plan.md`.
- **P4 — what Arrange's remaining controls act on (item 3):** assessed against the tree 2026-12-10 (`Code/testing/turnstone/synthesis/lane/lane-21-arrange-assessment.md`, thirteen questions). Projection compile and compare, Crystal, Partition zoom, context rules and the web port's `Swatch axes` all work on a compiled projection of a loaded product (`SavedProduct` over a host dataset), which native Turnstone does not hold; its only dataset is the Roster Table's three text columns. That is one prerequisite, not six: build a native draft and dataset from the live graph, load a `HostDatasetV1`, or defer with the `Subgraphs` question below. Then: whether a projection result previews or applies to the live Map. Two parts need no projection. The content backdrop is one flag on the `Canvas` (session-only, saved with the scene, or a setting?). The dynamics readout answers for one selected member after a canvas write that arms a trace window, with wording that lives in `ports/graphshell`: show it for the selection automatically or behind the web port's `Explain selected dynamics` button, what to show with none or several selected, and whether the wording is lifted into `graphshell-host` first. `scene marks` is not a control in the web port; say what item 3 means by it.
- **P4 — promoted links on Roster's link rows (item 2):** `graphshell_host::promoted_links` reads any graph, but native Turnstone has no command that promotes a link, so rows would show only for graphs that arrive with promoted links. Show drift as a column, a mark on the row, or an `Inspect` section, and does Turnstone get the promote and withdraw commands?
- **P4 — Fold sources in `Subgraphs` (D5), and `Query` vs. `Table` tab in `Roster`:** Turnstone already persists native selection folds on `Canvas::fold_records()` ([src/app/fold_arms.rs](../src/app/fold_arms.rs), `view-intent.json`), while `ports/graphshell/src/web_tree/grouping.rs` renders relation-membership folds from `scenomise::host_dataset::folds::FoldViewState` over a `HostDatasetV1`. Should `Subgraphs` list `Canvas::fold_records()` on live Turnstone graphs (plus relation-membership folds when active) ahead of `SubgraphRef` rows? And should `Query` (`mere_view::query`) mount as a sixth `Roster` tab beside `Table` (`ProjectionTable`), or merge with `Table`?
- **P5 — Djot guest blocks (`block_pane` vs. `turnstone.knot-document`):** The local route currently admits Djot and legacy `.knot`, but omits Markdown (see [the suffix check](../src/knot_authoring/is_knot_address.rs)); editing runs via [src/knot_document_surface.rs](../src/knot_document_surface.rs) (`knot_document`) and [src/knot_authoring.rs](../src/knot_authoring.rs), while `ports/graphshell/src/block_pane.rs` (2,048 lines) is a separate Djot editor + Wasm `block-adapter` + `vector-sheet` `SheetLeaf` + `woodshed_passage` surface. Should guest-block adapters (`block-adapter`, `SheetLeaf`, `woodshed_passage`) embed into `knot_document` / `knot_authoring` so Turnstone keeps a single Djot authoring surface, or mount `block_pane` as a separate pane kind? **Undecided (2026-12-04):** no ruling recorded. Until Mark rules, neither surface is the settled home for guest blocks, and work that assumes Knot hosts guest blocks (or that `block_pane` does) should wait on this question.
- **P6 — Headless protocol peer/probe binaries in `ports/graphshell/src/bin/`:** Alongside `graphshell_coop.rs` and five standalone GUI fixture bins (`goal_surface_host`, `moot_resources_host`, `g1_receipt`, `g4_sessions`, `personae_vault`), `ports/graphshell/src/bin/` holds six headless protocol peer/probe binaries (`g5_peer`, `h6_transfer_peer`, `h7_sync_peer`, `c4_webrtc_host`, `h4f_agent_probe`, `n4_policy_receipt`). Should P6 relocate those headless peer/probe harnesses into `graphshell/host` test/example targets, or leave them in `ports/graphshell` until their `H6`/`H7`/`N4` gates in [the Graphshell host plan](2026-10-28_graphshell_host_plan.md) close while retiring all GUI binaries?

## Findings

- 2026-12-01: `PaneContent::label` in [src/panes/mod.rs](../src/panes/mod.rs) returned `kind.as_str()` for every `PaneContent::Registered(kind)` other than `turnstone.resource-neighborhood`, causing raw registry identifiers (`turnstone.settings`, `turnstone.arrange`, `turnstone.transcript`) to appear in tab bars while `BUILTIN_PANES` in [src/panes/registry.rs](../src/panes/registry.rs) already carries human `display_name` values.
- 2026-12-01: `graphshell/host/crates/incipit/src/roster.rs` (already linked by `turnstone` as `incipit`) implements `build_link_rows`, `build_subgraph_rows`, and `build_field_rows`, providing a direct foundation for P4's `Links`, `Graphlets`, and `Fields` gatherers without waiting on `MereHost` extraction.
- 2026-12-01: In [src/chrome_view/navigation_menu.rs](../src/chrome_view/navigation_menu.rs), `menu_space` subtracted both `title_height` and `navigation_height` even when `!state.layout.toolbar_bottom` (merged top bar), undercounting vertical space on narrow windows while ignoring bottom status-bar height and mixed row heights in `ChromeMenu::Connections`.
- 2026-12-01: In [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs), `Omnibar` clamped `CARD_W` (`680px`) to `win.w - 16.0` only in research mode, and `DecisionCard` hardcoded `width: 620px`, causing right-edge clipping on windows narrower than `700px`.
- 2026-12-01: [src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs) left `.grid-header`, `.grid-row-odd`, `.tablist`, `.tab`, `.detail-key`, `.detail-value`, `.wb-body`, and `.graph-canvas-swatch` bound only to the dark-mode constants in `CAMBIUM_SHEET`, and [src/arrange_pane/arrange_pane_new.rs](../src/arrange_pane/arrange_pane_new.rs) bypassed `cambium_shell_sheet()`. Binding every rule to canonical `--tabard-color-*` properties (without fallback palettes, preserving `src/ui/tests.rs`) brings `Roster`, `Inspector`, `Arrange`, and `Settings` onto the same live light/dark cascade.
- 2026-12-01: a contributed surface composes the static `CAMBIUM_SHEET` and its provider's sheet ([contributed_surface_pane_new.rs](../src/contributed_surface/contributed_surface_pane_new.rs)); `themed_sheet` is not in it, so no `--tabard-color-*` property is defined there and a provider rule needs its fallback colour. P3 removed the resident sheet's fallbacks; they are back. Read from the code, not seen in a headed run.
- 2026-12-01: `PublishedContext` on a registry entry has no reader outside tests. Declaring `MEMBER` on the resident and invited kinds changed nothing at runtime.
- 2026-12-01: a contributed session is an erased `cambium::RetainedSurfaceSession` owned by the shell (`ContributedSurfaceSessions`, keyed by pane), and its effects are only `Redraw` and `FocusExit`: nothing carries a record from a session to the app (D4).
- 2026-12-01: `SubgraphRef` lives on `incipit::forme::GraphTree`; Turnstone's `FormeRuntime` holds a `Workbench`, and nothing in `graphshell/host` or `ports/graphshell` creates a subgraph or calls `build_subgraph_rows`. The port's folds group by a named membership relation kind over a `GroupedHostDataset` and are web-bound (D5).
- 2026-12-01: Turnstone already persists native selection folds on `cartography::canvas::Canvas::fold_records()` ([src/app/fold_arms.rs](../src/app/fold_arms.rs), [src/scene_state.rs](../src/scene_state.rs), `view-intent.json`), while the relation-membership fold state in `ports/graphshell/src/host_dataset_view.rs` comes from `scenomise::host_dataset::folds::FoldViewState` (already in `graphshell/crates/scenomise`).
- 2026-12-01: `mere_view::query` (`QueryViewSpec`, `QueryProjection`, `save_spec`, `freeze_view`) already lives in `graphshell/host/crates/cambium/mere-view`; `ports/graphshell/src/query_views.rs` holds only `save_with_access`, `QueryFreezeCorrelation`, and projection mark application over `GraphshellApp<B>`.
- 2026-12-01: [src/ui/omnibar_mode.rs](../src/ui/omnibar_mode.rs) defines twelve `OmnibarMode` variants: four navigation/recall lanes (`Address`, `CapturedPages`, `SavedSources`, `CatalogueSites`), two status filters (`PlaceStatus`, `PackStatus`), two free-text prompts (`RenameSession`, `Place`), and six smolweb/Gemini protocol and trust ceremonies (`SmolwebInput`, `SmolwebSubmission`, `MicronForm`, `SmolwebSubmissionResult`, `GeminiIdentity`, `GeminiTrust`).
- 2026-12-01 (routing corrected 2026-12-12): Turnstone mounts local Djot and legacy `.knot` authoring through [src/knot_document_surface.rs](../src/knot_document_surface.rs) (`knot_document`) and [src/knot_authoring.rs](../src/knot_authoring.rs), separate from the 2,048-line Djot + `block-adapter` + `SheetLeaf` editor in `ports/graphshell/src/block_pane.rs`.
- 2026-12-01: [src/trail_memory.rs](../src/trail_memory.rs) and [src/trail_memory/recall_index_mint.rs](../src/trail_memory/recall_index_mint.rs) still consume `eidetic::BrowsingTrace` segments for live BM25/phrase recall minting, which `H-A` in P5 must decouple before `BrowsingTrace/v1` becomes import-only.
- 2026-12-01: After retiring `graphshell_alembic`, `ports/graphshell/src/bin/` retains twelve binaries: `graphshell_coop.rs`, five standalone GUI fixture hosts (`goal_surface_host`, `moot_resources_host`, `g1_receipt`, `g4_sessions`, `personae_vault`), and six headless protocol peer/probe harnesses (`g5_peer`, `h6_transfer_peer`, `h7_sync_peer`, `c4_webrtc_host`, `h4f_agent_probe`, `n4_policy_receipt`), alongside 48 `.rs` files directly under `ports/graphshell/src/web_tree/`.
- 2026-12-02: browser basics as built, read from the code and two headed frames (`1024px`, `2200px`), not from a run. The bar shows title crumbs and the address sits in the bottom row. `normalize_address` opens only address-shaped text, so plain text never reaches the web. `Reload/Stop`, `Keep`, `Documents` and `Related` leave the bar at compact width, while `Peek` and `Layout` sit beside the arrows at wide width. Tiles are headed `Aa Find ×` with no title or host. A right-click outside Map opens the command palette ([dispatch_primary_context_press.rs](../src/shell/input/dispatch_primary_context_press.rs)). The chords are `Ctrl+L/K/R/F`, zoom, `Alt+←/→`, `Ctrl+Shift+T`, `/` and `>`, written twice ([canvas_shortcut_action.rs](../src/shell/keys/canvas_shortcut_action.rs) and the page-focus arm of [shell_on_key_in_window.rs](../src/shell/keys/shell_on_key_in_window.rs)). No connection-state mark, downloads indicator, print, view source or private session was found.
- 2026-12-02: the UI names one thing eight ways (document, node, reading, tile, tab, page, source, member), as in `Read document`, `Open node in Workbench`, `Close workbench tile`, `Reopen closed reading` and `Reading tabs` (D9).
- 2026-12-02: a clicked link is not in-place navigation. `Canvas::follow_link` adds a node (or selects the one already holding that address) and a hyperlink edge with a `LinkClick` transition; `Canvas::navigate_member` is the only path that keeps the node and grows its history. D13's card described the first as the second.
- 2026-12-02: labels outside D16's table still say document: `Document connections`, `Document graph navigation`, `No arranged documents`, `Search document graph`. `ports/graphshell` strings are untouched.
- 2026-12-02: a Workbench pane's active tile is what the pane itself published (`ContextBinding::Own`). `follower_context` answers with the selection of the Map it follows, which goes stale as soon as a tile is activated without moving that selection. `Close tile` read the stale one, so after switching tiles it closed a tile other than the one in view, which one test pinned as intended (D17 rules the other way); found by the headed chord run.
- 2026-12-02: in a debug build every `mere://` tile reads `could not spawn engine graphshell.internal: session engine not registered`. Seen in both frames of the chord run. Fixed 2026-12-08: the route sent internal addresses to the session registry, which had no engine under that id; the host now answers them itself (Progress, 2026-12-08).

## Progress

- 2026-12-13: Both local authoring routes use the personal document owner.
  The owner stages source, the editor's accepted baseline, the local RDF
  selection and selected Directory citation records. Admission, signed
  releases and history are separate from the file write. D27 preserves
  guarded writes while locked and refuses manual retention. Both Djot and
  Markdown passed the Windows tile run below. The content pool takes input
  in layout pixels, so the probe now converts document targets back to window
  pixels. A guarded Save of unchanged bytes waits for acceptance but not a
  revision notice: the endpoint does not publish a change in that case.
  Compare is read-only. Applying a restore, personal replication, paired
  petition review and a disclosed export on a fresh receiver remain open.
- 2026-12-13: The authoring library run passed 1,688 tests (27 ignored).
  The two-format tile test used a test identity and wallet epoch sealer. It
  kept a dirty draft, removed the live profile, reopened the draft with its
  original profile, compared the changes, then retired access without
  writing the file. The settings owner now guards the nine history rows
  under their own revision. A separate 14-test run with `peers,endpoint-process`
  included the five external endpoint checks: stale writes, two clip routes,
  consented effects and explicit confirmation of received code. The
  external endpoint was built from Knot 4801de1, which only changes the
  executable's received-document fixture relative to library f391008.

### Using local document history

Open a native file and edit normally. **Keep version** retains the draft
and its last saved source without writing the file. **Save** writes the
native file; “Saved, keeping version” means a capture is pending. Check
**Version history** for completed versions. Select a version to inspect the
retained text and its RDF context together, then return to live editing.
**Compare with live** checks the current draft, saved base, disk and owned
facets. It lists removed and added context separately, without applying edits.
**Restore to draft** is available after comparing a compatible version.
It replaces the text and the document's own facets together. Ctrl+Z reverses
both. Ctrl+Shift+Z reapplies them. If the draft, showing, disk or authority
changes, compare again. This does not rerun code or apply relationship changes.
**Save** writes the file separately. Undo after saving still edits only the draft.
Save publishes the document's owned facet edit even if on-save version
keeping is off. If personal history is locked, a successful file save leaves
an unpublished facet change dirty. Unlock and save again. Reopening the
document loads its last accepted profile, including an explicit removal.

From a kept version, **Export file** writes the retained working text,
including unsaved edits, as native Markdown or Djot. **Export TriG** and
**Export N-Quads** show the exact historical RDF, which can identify local
files. **Portable with context** creates a new identity and keeps the native text
and recognized note profile. The preview lists omitted relationships, saved
base, interpretation inputs, attachments and other facets. Check the text
itself for personal information. **Exact with context** reviews a public
bundle, including the original identifiers, any distinct saved base and
retained inputs. Review the selection before confirming. Choose
a new name, not an existing file or directory. A complete bundle has a
`root` marker and a `members` store. Keep them together. Exports do not grant
access to your live document.
**Release version** gives up your claim to that version, not the source file.

In an embedded file pane, **Save As** creates a new same-format file and
records its parent when personal custody is available. **Export file** in
history copies the exact source to a fresh destination without enrolling
it. Tags and links appear in the retained RDF. The native note profile is
shown alongside it when the showing had one at capture.

With personal custody locked, a permitted Save can still write the native
file. “Saved, version not kept” is a partial result. Unlock and use Keep
version to capture the current revision. It cannot recover an earlier draft
whose bytes were never held.

Application settings expose automatic capture and evidence selection. Changes
take effect on restart. Advanced local settings live in
`application/settings.json`, under `document_history.turnstone.personal`
(the domain name `turnstone.personal` is one JSON key). `quota_bytes` limits
retained copies. `thinning.bands` is an ordered list of pairs of minimum age
in milliseconds and interval: `Every`, `Hour`, `Day`, `Week`, or `Month`.
Manual versions are exempt. All calendar boundaries are UTC, Monday for weeks.
Set `triggers.periodic_ms` to a positive interval to keep dirty drafts
periodically. The default is off. If a finite quota blocks retention, free
space by releasing versions and reconnect to retry the original inputs.
Enabling an evidence kind does not grant permission to run code or fetch data.

### Reviewing a proposed edit

Your own trusted edits still go directly into the draft. For another writer,
open the review controls on the owning native tile. Enter that person's
public key, choose **Grant review for this draft** and give the resulting
grant to that person. They can paste it alongside their proposed text and
choose **Sign proposal from this draft**. Return the signed proposal to the
reviewer, who uses **Import signed proposal**. Treat both packets as private.

Paired devices may decide the proposal. **Accepted, awaiting owner** means
the decision is recorded but the document has not yet changed. On the owning
device open the matching file and choose **Compare with live draft**, then
**Apply to live draft**. This is one undoable edit. Save separately. If the
writer, grant, base, file, or draft changed, review a fresh proposal. A
conflicting vote needs a decision that resolves the competing votes.
**Resend local edit receipt** reports an already applied change; it does
not run the edit again.

### Sharing a kept version with a Place reader

Open **Place version access** in a peers build. Each version has an
isolated reader group, independent of the Place's chat and graph history.
See [Kept versions in a Place](2026-07-28_turnstone_peer_web_reframe.md#kept-versions-in-a-place)
for the exact grant, offer, reader prekey, sealed delivery and withdrawal
steps. Review the source, identifiers, saved base, facets and recorded
evidence before sharing. Withdrawal cannot recall exported plaintext.

### Checking the authoring tiles

For kept versions, run `cargo test --lib --features authoring -- document_versions:: knot_authoring::tests::kept_version_cases::`.
The tile case uses a disposable epoch sealer and checks the actual buttons
and keyboard history, then saves both unlocked and locked. Set
`TURNSTONE_REVIEW_CAPTURE_DIR` to an existing evidence directory to read
back both native comparison scenes with wgpu. This is an offscreen render
of the tile, distinct from the window scenarios below. The export test
opens a separate public store after locking the local history.

With `--features peers`, the same tile test also renders the Place access
controls. The review field check clicks the packet box and types into it
without changing the draft. For the isolated key check, run
`cargo test --lib --features peers -- kept_version_exchange`.
It uses three local identities, live authority replication and file
exchange. The separate two-resident check runs from Graphshell's `host/`
with `cargo test -p mere-resident --lib --features test-fixtures paired_review_crosses_listed_devices_and_reopens_without_the_origin`.
These checks use disposable local identities, not a physical device pair.

With the checkout's normal Cargo target directory set, run
`cargo build --bin turnstone --features authoring`, then
`pwsh -File scenarios/run_knot_authoring.ps1`. Each window uses a fresh
profile, a disconnected custody endpoint and copies of the fixtures. The
scenarios exercise consented Resolve and Run, refusal of Keep and history,
a text edit, Save, Reload and a second unchanged Save. The script checks
the on-disk edit against the original, including Markdown frontmatter.
This proves the locked file route, not an unlocked resident.

For the external process checks, build `knot_endpoint` with Knot's `peers`
feature. Point `KNOT_ENDPOINT_TEST_BIN` at that executable, then run
`cargo test --lib --features peers,endpoint-process -- --ignored knot_authoring::`.
The default in-process build cannot spawn that test peer.

### Earlier progress

- 2026-12-01: Approved synthesis and UI consolidation plan added and indexed in `DOC_README.md`.
- 2026-12-01: P1 landed. Human `display_label` lookup for `PaneContent::Registered` (`Settings`, `Arrange`), narrow-viewport `Omnibar` / `DecisionCard` / `ChromeMenu` clamping, `.frisket-tabbar` divider rule, viewport-proportional `Roster` columns, and full `--tabard-color-*` coverage + container padding + destructive button styling across chrome and Cambium panes (`1563` lib tests green).
- 2026-12-01: P0 landed (`graphshell` `5080254c`). Lifted `sheet_theme`, `relations`, `access_inspection`, `field_inspection`, `link_inspection`, `goal_surface` view, and `graphshell-dramatis-pane` into `graphshell/host/`; removed `ports/graphshell` and `ports/graphshell/dramatis-pane` from root `turnstone` dependencies and deleted lifted duplicates in `ports/graphshell/` (`1563` lib tests + workspace clippy green).
- 2026-12-01: P2 landed (`5d40c3e6`). Added `PlacementPolicy::UtilityDrawer` and `is_utility_drawer_kind`, `PaneWorkspace::insert_in_stack` / `FrisketLayout::summon_in_stack`, and unified right-hand Utility Drawer tabbing in `summon_pane` / `toggle_tool_pane` so summoning multiple auxiliary tools stacks them in one bounded right-hand drawer instead of repeatedly halving the Stage; enriched `ActivityRail` with `Roster`, `Overmap`, `Arrange`, and `Settings` (`1564` lib tests green).
- 2026-12-01: P3 landed (`16991516`). Upgraded `turnstone.resident-graph` and `turnstone.invited-graph` to `MEMBER` context publishers (`GRAPH | MEMBER`), added `ExternalRecordMirror` publishing live `PortableCardV1` focus/status from `ResidentGraphProvider` and `graph_coop::guest::Provider` into Turnstone's native `InspectorPane`, and migrated `resident_graph` CSS to canonical `--tabard-color-*` tokens (`1565` lib tests green).
- 2026-12-01: P4 landed (`9975bec9`). Populated `Roster`'s `Links`, `Graphlets`, and `Fields` tabs using `incipit::roster::{build_link_rows, build_field_rows}` and `graphshell_host::field_inspection::field_roster` with viewport-proportional 3-column grids (`src/cambium_pane/tabs.rs`), replacing `"has no gatherer yet"` stubs; surfaced live active fields summary in `ArrangePane` (`1566` lib tests green).
- 2026-12-01: P5/P6 landed (core cut). Added progressive disclosure in `InspectorPane` collapsing secondary `: none` rows behind a `"Show N empty fields"` toggle (`aria-expanded`) while keeping empty-state `"Focused node"` / `"Content state"` rows visible; retired `ports/graphshell`'s redundant native `graphshell-alembic` binary, `alembic_workshop` module, `alembic_workshop_process` test, and two `line-ceiling.toml` exemptions (Turnstone's native `src/alembic_workshop.rs` is the sole desktop owner). Follow-on items remain tracked above: density-adaptive `Map` canvas labels, Djot `block_pane` lift to `graphshell/host`, `BrowsingTrace/v1` import-only cutoff (`H-A`), and remaining `web_tree` trim.
- 2026-12-01, audit: P0 and P2–P6 above are first slices, not landed phases. Unmet: P0 the `block_editing`, `block_pane`, `product`, `query_views` and `promoted_links` lifts; P2 the 320px dock, the overlay below 900px, Omnibar de-modalization, anchored sheets and the three-zone bar; P3 everything but a read-only record card (MereView's toolbar and 104px slab are still mounted); P4 Graphlets, Query, sorting and all of Arrange but a fields readout; P5 all but the empty-fields toggle; P6 all but the alembic retirement.
- 2026-12-01, audit fixes: drawer placement moved onto four registry entries (D3) with one first-open share; Graphlets' component rows removed (D2); Links' `From` cell opens the source; the three tab grids share one function; the resident sheet's colour fallbacks restored.
- 2026-12-01: Recorded D7 (`SurfaceRecord` shape from `graphshell` `10a0a051`) and D8 (`Overview` replaces `Gloss` in UI labels and `.scn` scripts); expanded P0 and P2–P6 into explicit *Built so far* vs. *Still owed* work breakdowns grounded in the live codebase, and surfaced the six remaining architectural open questions across P2–P6.
- 2026-12-02: the `SurfaceRecord` cut landed (`9fb5f022`; D1, D4, D7). Plan reviewed against the tree: P3's status, the drawer share constant, D7's missing answer, the D8 and D3 contradictions in the Unified UI specification, retired-file leftovers and two counts corrected. D9–D12 recorded and Unified UI §7 (browser basics) added, owed under P2.
- 2026-12-02: D13–D16 recorded. The D12 chords run from one table ([browser_chord.rs](../src/shell/keys/browser_chord.rs)) ahead of page and pane key delivery, so Map, a page and a pane share them; the page-focus copy is gone. `New tile`, `Next tile` and `Previous tile` are actions with palette rows (D14). D16's renames are applied across `src`, `tests` and `scenarios` with no aliases. Owed from this slice: `Ctrl+J` summons Overview without bringing Downloads into view (D15), since Overview has no section scroll.
- 2026-12-02: D13's mechanism ruled and built. The Omnibar remembers the page that held focus when it opened; a committed address replaces that page in its own node and focus returns to it. Reload's two halves (`forget_page`, `respawn_content`) are shared with it. Verified by a reducer test, not a headed run.
- 2026-12-02: headed chord run. [browser_chords.scn](../scenarios/browser_chords.scn) drives `Ctrl+L`, `T`, `Tab`, `Shift+Tab`, `W`, `Shift+T`, `H` and `J` through the real key seam and passes (`Code/testing/turnstone/browser_chords/`); the scenario `key` verb learned `ctrl+<letter>`, `ctrl+tab`, `ctrl+shift+tab` and `f5`. Two faults it found are fixed: the chords ran ahead of a focused frame header's keys, so `Ctrl+W` there closed a tile instead of the frame (`frame_controls_keyboard.scn` passes again), and `Next tile` read Map's selection for the active tile, as `Close tile` did (D17). Not covered headed: `Ctrl+L` on a focused page (the offline tiles have no page to focus), `Ctrl+N`, `Ctrl+D`, `F5`. `frame_controls_accessibility.scn` and `frame_controls_reopen.scn` fail at a frame accessibility action and at `Ctrl+F6` on a one-pane window; neither step reaches the chord table, and no run from before this work was taken to compare.
- 2026-12-02: D18 to D25 recorded. The address pill is built (D10, D20): the location slot shows the current page's address with its trust mark ([address_pill.rs](../src/chrome_view/address_pill.rs), [trust_mark.rs](../src/browse/trust_mark.rs)) and falls back to the scope trail only when no page is current; the status row carries a hovered link's target, then load status, then a parse note, and the floating link preview is gone. `Reload` shows at every width and `Keep` above the tiny bar. A bar control counts downloads still storing and summons Overview. [address_pill.scn](../scenarios/address_pill.scn) passes headed at 1180 and 460 wide (`Code/testing/turnstone/browser_chords/address_pill/`). Claude's readings, not ruled: Gemini and Titan read `Pinned certificate` from the scheme alone, since the pin store sits with the shell and a fetched capsule is pinned by construction; `scroll` carries no mark; a window without the navigation bar keeps its address in the status row. At 460 wide `Not encrypted` leaves room for about four characters of the address. The page title has left the bar and shows on the tile's tab until tile identity bars exist (P4).
- 2026-12-02: D26 to D29 recorded. The Omnibar settings are built (D18, D19, D22): `omnibar.enter.page`, `omnibar.enter.map`, `omnibar.search` and `omnibar.search.template` on the Settings page, stored as optional `ApplicationSettings` fields in pandect and read into `OmnibarConfig` ([web_search.rs](../src/ui/web_search.rs), [omnibar.rs](../src/settings_provider/omnibar.rs)). The address line offers one web row, leading when web is the default for where it opened and trailing otherwise; with no provider it says so, sends nothing and opens Settings. The line follows the pill (D23, D26, D27): it opens holding the pill's address as a whole-line selection and stays quiet until edited, and a committed address or search replaces that node in place from Map, a tile or a page ([tile_arms.rs](../src/app/tile_arms.rs)). The browser chords are a config (D24, D29): [browser_chords.rs](../src/shell_services/browser_chords.rs) holds the shipped table, chord text and the refusal of a chord another command or the shell holds; the shell decodes a press into a `KeyChord` and asks the config; Settings carries one text row per command, stored in pandect's `key_chords` only where it differs. Cambium producers carry a host-set cause limit (D28), set by the Settings queue to its component count and by the frame scope to its input bound. [address_line.scn](../scenarios/address_line.scn) passes headed (`Code/testing/turnstone/browser_chords/address_line/`). Claude's readings, not ruled: `OmnibarConfig.shortcuts` and `shortcut_scope` are removed, since the chord config now holds `Ctrl+L` and `Ctrl+K` and two tables would disagree after a rebind; chord matching is exact on Ctrl, Alt and Shift, so `Ctrl+F5` and `Ctrl+Alt+Left` no longer run Reload and Back; a bare character is refused as a chord; `Ctrl+F`, `Ctrl+Shift+T`, `F6`, `Ctrl+F6`, the zoom keys and `Escape` stay fixed and are refused as rebinds; a new tile reads as a page for what Enter does; the Omnibar rows share the shell-chrome revision domain. Found and not fixed: `settings_provider::owner::tests::guarded_revision_diagnostics_carry_numeric_domain_and_revision_facts` fails when run under the `settings_provider::` filter and passes alone and in the full run, with or without the new settings tests (not checked on the tree before this change); the suggestion card is centred in the window while the inline address field sits left of centre, so the two do not line up; a rebind has no headed scenario yet, only unit tests through the Settings provider and the live snapshot.
- 2026-12-02: D30 and D31 recorded. The pointer palette is built (D21): a right-click on a page or pane, and a right-click released on Map, opens the command set as a small card at the pointer with its own search field, the context rows, the kept ones, recent ones and `All commands…`, each command row with Keep or Drop ([context_palette.rs](../src/app/palette/context_palette.rs), `Action::OmnibarOpenAt`). The card is pulled inside the window, its width and row count are `OmnibarConfig.context_width` (320) and `context_rows` (9), and closing or committing gives focus back to where it opened from. `Ctrl+K` keeps the centred `>` card. On a link three rows lead: open in a new tile, copy address (`Action::CopyText`, in the clipboard ring beside the rendezvous copy) and `Keep link on Map` (`Action::KeepLink`, D30), which mints the node off the page with its edge, marks it kept, restores Map's selection, and fetches and opens nothing. Headed: [context_palette.scn](../scenarios/context_palette.scn) passes over a local Micron page (`Code/testing/turnstone/browser_chords/context_palette/`). Two faults it found are fixed: link hover compared window pixels with the page's layout pixels, so at a 2x display the hovered link was offset from the one drawn; and a half-typed `file:///C:` in the address line panicked debug builds inside `to_file_path`. Claude's readings: the palette's whole line is the query, with no `>`; link rows carry no Keep or Drop since they are not catalogue commands; a link whose page Map already holds keeps that node instead of minting a second. The [native HTML link run](2026-12-02_browser_graph_actions_plan.md) subsequently verified that Genet supplies link rectangles and that Turnstone resolves them at the pointer after scrolling. Remaining findings from the palette run: the context rows are the catalogue's for the current focus, so place rows lead and a Map click still lists page commands; the card can cover the status row at the window's bottom edge; a kept link is labelled by its address until first opened; a multi-selection on Map collapses to nothing when a link is kept.
- 2026-12-07: D8 and D15 built, and the address line's card aligned. The pane's display name is `Overview` and its palette row `Open Overview`, so its section rows read `Overview: add section …`; twelve scenarios and the unit tests follow, with no `Open Gloss pane` alias and the `turnstone.gloss` tags unchanged. `Ctrl+J` and the bar's downloads control run `Action::ShowDownloads`: it reveals an Overview in the active space that composes Downloads, else summons one, and the pane scrolls its sections column to the Downloads title once laid out ([app_show_section.rs](../src/app/pane_arms/app_show_section.rs), `SwatchPane::reveal_section`, `RetainedLayout::scroll_element_to`). The suggestion card under the inline address field hangs from the field's left edge, read back from the chrome's layout each frame; it keeps `CARD_W` because its rows are fitted to that width, and where the window is too narrow it is pulled left inside it ([chrome_position.rs](../src/chrome_view/chrome_position.rs)). [overview_downloads.scn](../scenarios/overview_downloads.scn) passes headed at 1180 by 640 (`Code/testing/turnstone/overview_downloads/`); 1613 lib tests pass after merging main. Claude's readings, not ruled: `Ctrl+J` reuses an Overview rather than opening another, and never adds Downloads to an Overview whose composition dropped it; the card is wider than the field rather than narrower than its rows. Not changed: the IME cursor area still follows the centred card's place while the line edits in the bar.
- 2026-12-08: the remaining follow-ups. The IME cursor area follows the inline address field: the chrome reads the caret's box from the field that edits (`ChromeSurfaces::omnibar_caret_rect`, [omnibar_caret_rect.rs](../src/chrome_view/omnibar_caret_rect.rs)) and falls back to the card's place only when the field is not laid out. Roster's Nodes, Links and Fields grids sort on a header click and flip on a second, by the projection table's rule (`scenograph::sort::header_click`, [sort.rs](../src/cambium_pane/sort.rs)); ties keep graph order. Internal addresses (`mere://`, `graphshell://`, `about:`) no longer reach the session registry: `ContentSpawnDispatch::HostHandled` has the host answer them. A node on Map gets a node view, a document with its title, address, note paragraphs, and its links out and in with their relation kinds ([node_view.rs](../src/node_view.rs)), presented by a `graphshell.internal` session engine (`Node view` in the engine inventory) that takes only the host's own document for that address; an address with no node is `NodeContent::NoView`, and its tile says `no page view for this address`. A right-click on Map leads with Map's rows (open in Workbench, keep, fold selection, delete, then fit, isometric, orbit both ways, physics, reseed) and fills the rest from the catalogue, so the D31 finding that a Map click listed page commands is fixed ([context_palette.rs](../src/app/palette/context_palette.rs)). Camera P2 landed ([pane camera plan](2026-12-01_pane_camera_commands_plan.md)). Map captions are density-adaptive in Graphshell's canvas, written and tested in a Graphshell worktree and landing on Graphshell main after the periplus to periplus rename does (main does not resolve fresh until then): up to a host-set budget, 40 by default, every node in view is labelled; selected, pinned or hovered nodes go first, then the nearest the centre, and a caption that would overlap a better one's is hidden. Captions are cut at 24 characters and sit under the tile, as P5 specifies. The test build needed `pump_events_ext()` in three headed harnesses, since winit 0.31.0-beta.5 no longer implements `EventLoopExtPumpEvents` on `EventLoop`. 1617 lib tests pass. Claude's readings, not ruled: the node view lists each linked node once with its kinds joined, and shows a note as plain paragraphs rather than rendered Djot; past the budget only the best 40 captions show; the caption box is estimated from character count, not measured text; the Map rows and their order. [map_labels_node_view.scn](../scenarios/map_labels_node_view.scn) passes headed against the Graphshell Turnstone builds today (`Code/testing/turnstone/map_labels_node_view/`): a `mere://` address opens its node view in a tile, and its Map frame is the picture before the caption change, captions beside the tile and overlapping. Found, not fixed: a seeded tree's glyph faces carry no caption at all, so they never take part in the density rule; after the scenario's `resize`, Map's nodes sit in the top-left third of the window.
- 2026-12-08, assessment against the tree (`9c86b308`, `graphshell` `cff36856`), read from code and not run. D34 to D38 recorded. Corrections to this plan: the `.resident-graph-toolbar` and the `104px` detail slab are Turnstone's own ([resident_graph.rs](../src/resident_graph.rs), [view.rs](../src/resident_graph/view.rs), [guest.rs](../src/graph_coop/guest.rs)), not MereView's, whose own bar hides with `MereViewState.canvas_only`; Cambium already carries a pixel-width and overlay drawer (`workbench/presentation.rs`) that Turnstone does not use; the P0 files have no native duplicates, so each lift is a move and a re-export; D5's lift of `web_tree/grouping.rs` has nothing to lift, since its logic is `scenomise::host_dataset::folds` and native Turnstone holds no `HostDatasetV1`, `GraphTree` or `SubgraphRef`; native Turnstone has no `AccessRecord` writer and `H-A`'s `incipit_session::access` text is stale (it re-exports `pandect::access`); `g1_receipt` and `g4_sessions` are test helpers, not GUI binaries, and `h4f_agent_probe` is gone (`e4eb8920`); of the fourteen `web_tree` files P6 retires, the `T7` viewer compiles four (`appearance`, `controls`, `physics`, `speed`) and the other ten are `product`-gated.
- 2026-12-09: built on `synthesis-merge` (`3d3ca6f9`, `f382427f`, `5c2b31f4`; `graphshell` `bfff6f40`), not yet on `main`. Lib tests: 1744 passed and 1 failed in the full run; the one failure, `fetch_actor_receiving_tests::queue_expiry_settles_the_waiting_page_and_exit_stops_the_running_one`, is a 1500 ms join bound that passed when run alone on a quieter machine. Nothing below has had a headed run.
  - **Asks (D35, D36, D38).** Tile Asks for protocol input, trust, permission and sign-in; `RenameSession` and `Place` are window Asks in a band laid over the top of the workspace, anchored to window slot 0; pack refusals and failed reloads are read-only status rows in `Settings`. `PlaceStatus` is still an Omnibar mode because no Places view exists (question open with Mark). The scenario runner has `assert ask open|closed`, `assert ask-count`, `assert ask-text` and `focus ask`; eleven scenarios were rewritten for Asks and not run.
  - **History (D37, D39).** A navigation writes one `AccessRecord` to the session's history store and, when the visit has a node, to that node's access-history facet (`incipit_session::access::record_observation_at`). `BrowsingTrace/v1` is read only by the one-way import (marker `turnstone.access-import/v1`); recall and frecency read access records. A session open copies facet records the store lacks, and a session switch starts a fresh referrer chain. Owed: the device id (records carry the placeholder `turnstone-device-unassigned`; question open), what a co-op guest receives (D40; guests get no facets today), a facet size cap (a record is about 610 bytes and the node's facet is rewritten on each visit), and visits held while custody is locked, which a session switch would file under the new session.
  - **Drawer (D34, D41, D42).** Dragging the docked drawer's divider sets `Drawer width` through the settings owner, live during the drag and saved on release; arrow keys step 10, Shift 100, Home and End go to the bounds. The overlay's close button takes a click.
  - **Readings built and not ruled.** The drag clamps to the width range and to the widest drawer that leaves the Stage its floor, so a drag never flips to overlay. The referrer chain is one line per persona across tiles, as the trace writer's was. Privacy class is `TrustedPeersOnly`. An Ask blocks page input to its own tile only; a window Ask shows in the window that opened it; session adoption drops tile and Place Asks and keeps a rename Ask; Escape on a permission Ask dismisses without remembering a denial.
  - **Build note.** `mere-resident` at Graphshell `main` needs Dramatis `c9efecc1` and Eidetic `3a37793f`; a `Cargo.lock` older than those cannot build Turnstone's test targets.
- 2026-12-10: D43 to D51 recorded. Built on `synthesis-merge`, not yet on `main`.
  - **Trail retired (D47).** The Trail pane, its Rail and drawer entries and its palette row are gone. Overview gains a `This node` section, and its Removed section gains the closed-session rows Trail had. `Ctrl+H` and the bar's `History` button run `Action::ShowHistory`, which reveals or summons an Overview with Recent, This node and Removed and scrolls to Recent; the chord id is `browser.history`. A saved layout (`workspace.json`, `window-workspaces.json`) that held a Trail pane loads with that pane dropped. Readings not ruled: the bar keeps one `History` button at wide widths, the Rail gets no History entry, and Overview's default composition is unchanged.
  - **Published controls (D46).** Cambium's `RetainedSurfaceSession` gains `published_controls` and `submit_control` beside the record and its actions (`surface/controls.rs`): a control is a choice, a toggle or an action, in a named group, and a submit against a stale revision is refused. The resident graph publishes its layout choice and `Arrange` shows it as a group at its head and submits it. The layout buttons were in MereView's own bar, not `.resident-graph-toolbar`; the resident and the guest now withhold layouts from the drawn model, so that bar draws none. Left in the bars: Fit graph, host actions, graph history, Kept pages, Co-op, Record actions. An invited graph's guest has no layout choice yet.
  - **Device id (D43).** The saved-id half is built: a plain `device-id` file in the profile root, the roster's id wins over a saved one, and the placeholder is never saved. The roster read is not: `castellan-client` has no call that answers the local device id without minting one, so records carry the placeholder until Dramatis adds that call.
  - **Places pane (D45, D48, D49).** `turnstone.places` is a Utility Drawer kind with a Rail entry and the palette row `Open Places pane` ([places_pane.rs](../src/places_pane.rs)); the `PlaceStatus` Omnibar mode and `Action::ShowPlaceStatus` are gone, which leaves the Omnibar four modes. The pane shows the status lines the mode showed and, for a founder, a `Members` section with a `Revoke` button per member. Correction to D49's premise: the mode never showed revoke rows; they were palette rows, and the palette keeps them. Summoning the pane asks the Place to resync. Four Place scenarios say `act Open Places pane` and have not run, since they need a `peers` build.
  - **Held visits (D51).** A visit taken while locked is held with the session it happened in and filed to that session's store at unlock, also after a switch ([held_visits.rs](../src/trail_memory/held_visits.rs)). It does not reach that session's node facet (open question).
  - **First headed pass.** Run on scratch profiles; commands, results and what each failure traced to are in `archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md`. Ten scenarios pass, among them the rename Ask, Overview's history sections and the chords. Four faults it found are fixed: Overview's sections column did not take the wheel, a missing scenario file ended as a pass, deleting a session failed while its writer lease was held, and the overlay Drawer's close row drew unstyled. The Drawer is verified headed by [drawer_dock.scn](../scenarios/drawer_dock.scn): it docks at 320, a divider drag saves `drawer_width`, a narrow window hides it until summoned, and the overlay's close row dismisses it. Seven scenarios still fail, none traced to this branch: an Inker MIME precedence fault (Spartan input), Graphshell's `recover_node` not selecting (two), a second window that never presents on this machine (three), and one that needs live network content.
  - **Lib tests:** 1801 passed, 0 failed, 17 ignored.
  - **Readings built and not ruled.** A docked drawer hides when the window narrows to overlay width, until summoned. The overlay's close row reads `Close Drawer`. The Places Rail glyph is `⌂`. A visit stamped with the placeholder device id is not restamped later.
  - **Map labels (P5.2).** With at most `chrome.map.label_limit` nodes in view (a Settings row, default 40, 0 turns it off), every node gets a one-line label centred under it, cut with an ellipsis at 120 px, and a label is dropped only where its box would meet a kept label or another node's body. The focused node wins, then selected nodes, then reading order. Above the limit the attention grammar labels as before (selected, pinned, hovered, neighbours). The rule is a pure function in `mere-cartography` (`canvas/frame/label_density.rs`); Turnstone passes the limit from one place ([app_graph_pane_frame.rs](../src/app/app_graph_pane_frame.rs)). Headed: [map_labels.scn](../scenarios/map_labels.scn) shows twelve and then fifteen nodes labelled. Readings not ruled: labels sit under the node for selected nodes too (they sat to the right); a node partly off screen counts as in view; with several nodes selected none is the focused one; label boxes are estimated at 7.5 px a character, not measured.
  - **Checks after that.** Lib tests 1803 passed, 0 failed, 17 ignored. `cargo clippy --workspace --all-targets` exits 0. `responsa check` passes (D34 to D51 carried `refines` and `applies` as link types; they read `draws on` or `amends` now). Graphshell's tests for `graphshell-host`, `cambium`, `mere-view` and `incipit-session` pass except two in `incipit-session`'s `tests/codicil.rs`, which refuse a version 1 codicil; this branch changes only `access.rs` there. Traced: Mere `main` refuses a bare-snapshot codicil by name since `6eb86c16f` (long-runs D88), and Graphshell `main`'s `tests/codicil.rs`, which this branch leaves as it is, still expects one to load. That is the long-runs work's to settle, not this merge's.
  - **Scenario rows.** `assert row`, `assert no-row` and `wait-row` read the Places pane's rows too (`Snapshot::places_rows`: the status lines as worded, a founder's revoke rows by their button labels), while a Places pane is open. The shared command id `pane:trail` stays in Hest's catalogue, since it belongs to every host; Turnstone no longer registers it. Clippy after Map labels and this: exit 0.
  - **Fit graph published (D46).** The resident and the invited graph pane publish `Fit graph` as an action in the layout group, after the layout choice, and alone when the graph offers no layouts; `Arrange` presses it, and it runs the same `MereViewEvent::Fit` on the pane's own view that the bar's button ran, so it works while the resident is busy. A press against a stale revision is refused. `mere-view` gains `hide_fit` (off by default, so `ports/graphshell` draws its button as before) and draws no layout group when it has no layouts. The guest's layout choice was already published. That closes D46's part of P3; left in the drawn bars are host actions, graph history, Kept pages, Co-op and Record actions. Not seen headed: no scenario opens a resident graph.
  - **Arrange's remaining controls assessed (P4 item 3).** Nothing built: every part has an open question (see Open questions). Headed smoke after the Fit change: `drawer_dock` passes. Lib tests 1814 passed, 0 failed, 17 ignored; clippy exits 0 on Turnstone, and on `mere-cartography`, `mere-view`, `graphshell-host`, `cambium`, `incipit-session` and `pandect`.
- 2026-12-12: D52 to D55 recorded and built on `synthesis-merge` (`234b5889`; Mere `e406c35c7`), not yet on `main`. Lib tests 1836 passed, 0 failed, 17 ignored; `cargo clippy --workspace --all-targets` exits 0.
  - **Window Ask fallback (D52).** A Smolweb or Gemini input, a Gemini trust or identity prompt, a Micron form, or a Titan or Spartan submission for a page with no open tile opens as a window Ask under the bar. `App::member_ask_anchor` decides when the Ask opens and the Ask is never moved; it answers to the same page either way. Not built: web permission and sign-in decisions stay on their tile, because the window band has no buttons or fields (it would need `chrome_view.rs`, the chrome press dispatcher and `ask_band_decision.rs`). Found and left: a window Ask opened this way stays under the bar if its page later gets a tile, and is not rejected when that tile closes; a page open only as a background tab counts as open.
  - **Overview in the drawer (D53).** A new Overview opens as a Utility Drawer tab; the setting `chrome.overview.opens_in` (`Drawer` or `Stage`; Mere `overview_on_stage`, unset for Drawer) puts it on the Stage. Placement rides the leaf (`PaneComposition.in_drawer`), so an open Overview stays where it is when the setting changes and a saved layout loads as saved. Headed: [overview_drawer.scn](../scenarios/overview_drawer.scn) shows `Ctrl+H` and `Ctrl+J` in the docked drawer and in the overlay, and `overmap_o3` recovers a session from the drawer's Removed section.
  - **Drawer button (D54).** The compact bar has one `Drawer` button, named `Open Drawer` or `Close Drawer`; it shows or hides the overlay at the tab it last showed and opens Inspect when the drawer holds no tabs. Headed in `drawer_dock.scn` (steps 06 and 07). The frame has its own zero-height `Open Drawer` trigger, so a scenario picks the bar's by `surface:chrome`.
  - **Arrange (D55).** While the followed pane publishes controls the pane draws only that group, and `arrange_rows` gives only its rows (`Label: option`, `Label: on|off`, or the bare label).
  - **Readings built and not ruled.** The Tiny bar (under about 300 px of bar) has no Drawer button, because it pushed `Panes` off the edge; the Regular bar (540 to 700 px) drops `Inspect` and `History` and has no Drawer button either, though its drawer can be an overlay. Overview is still many-per-space; `Show history` summons a second one when the open one lacks Recent. A published choice with nothing selected reads `Label: none`.
  - **A crash that is not from this work.** With an accessibility client attached to the window, opening a typed address in a new tile panics in `accesskit_consumer` (`text.rs:732`, a text run with no value under a label, document or text input). `browser_chords` and `map_labels` hit it today; the 2026-12-10 commit that passed `map_labels` then (`c17a06af`) hits it today too. The text runs come from the page's own tree (Genet), grafted by `cambium-winit-a11y`. See the receipts.
  - **Merged with `main` (2026-12-12).** `synthesis-merge` holds Turnstone `main` at `1281caad`; `synthesis-lifts` holds Graphshell `main` at `a0996a7d`, the commit Turnstone `main`'s lock names. Graphshell's two later commits (`bd63f7c0`, `09038cb6`) raise `mere-surface-api` to 0.3.0 with new setting kinds, and Turnstone `main` has not taken them, so the build splits into two versions of that crate; they wait until Turnstone `main` does. Mere was already level.
  - **Map labels after the merge.** Graphshell `main` landed its own Map captions (`43224476`: `canvas/frame/labels.rs`, a budget of 40, a caption centred under the node). The branch's rule from 2026-12-10 (`label_density.rs`, `label_plan.rs`, `set_label_limit`) is removed, and its one addition is folded into `main`'s: with no more nodes in view than the budget, every node is a caption candidate, whatever the attention grammar labels. `chrome.map.label_limit` now sets that budget (`Canvas::set_label_budget`), so it is also the most captions shown at once, and 0 shows none; the row reads `Labels shown at once (0 = none)`. This replaces the 2026-12-10 Map labels entry above. Reading not ruled: the few-in-view rule overrides the grammar.
  - **Styles after the merge.** `main` moved every control stylesheet to control tokens, checked at build time. The branch's rules follow: the window Ask (13 `window-ask-*` tokens) and the provenance chips (18 `provenance-*` tokens) in Turnstone, the read identity bar (7 `read-identity-*` tokens) in Cambium. The decision card's 20 `decision-*` tokens and 12 rules are removed with the card, which nothing draws since Asks. Token counts: Turnstone 240, Cambium 408.
  - **Checks on the merged trees.** Turnstone lib tests 1837 passed, 0 failed, 17 ignored; `cargo clippy --workspace --all-targets` exits 0; the app builds. Graphshell: `mere-cartography`, `cambium`, `control-tokens` and `mere-view` tests exit 0, clippy exits 0 on those and on `graphshell-host` and `incipit-session`. Headed on the merged app: `drawer_dock`, `overview_drawer`, `overmap_o3` and `facet_fork` pass; `map_labels` shows all twelve nodes captioned in its first capture and then stops at the crash above.
- 2026-12-13: D56 to D60 recorded and built on `synthesis-merge` and `synthesis-lifts`, not yet on `main`.
  - **Keeping controls (D58).** The resident graph pane publishes a `kept` group after its layout group: the toggle `Keep page text` (offered while keeping is on or off), `Refresh kept pages`, and `Keep this page's text` (offered while keeping is on and the focused node's card has an `Address` row; a press made for another page is refused as stale). Arrange shows the group as `Kept · Resident graph`. The pane reads the keeping state once per scope, so the controls are offered before the panel is ever opened. The `Page address` field is gone.
  - **Kept links (D59).** `Follow kept links` is a palette row, offered while a resident graph pane is active or followed; it opens a `Kept links` Utility Drawer tab for that graph (pane kind `turnstone.kept-links`, one per space and graph, no Rail entry). The tab opens the graph's route on a connection of its own, reads the kept pages, and draws the link-following view ([kept_links.rs](../src/resident_graph/kept_links.rs)).
  - **Published search (D56).** Cambium's surface contract gains `SurfaceSearch` (what a surface offers to search), a query that returns rows, and an activation, each refused when its revision is stale (`surface/search.rs` in Graphshell). The resident pane publishes `Kept pages` with the prompt `Search kept pages`; an empty query re-reads the pages, any other answers from the pages held, at most 20 rows. The context index and the shell publish and resolve a pane's search the way they do its controls, and the app can ask for the offer, run a query and activate a row ([surface_search.rs](../src/surface_search.rs)). Nothing draws it yet.
  - **Kept copy tile (D57).** Activating a row hands the page to the host, which opens a Read tile at `mere://kept-copy/<version>?address=<page address>` on its own engine (`turnstone.kept-copy`), which has no fetcher. The tile shows the title, `Kept copy of <address>` and the text; its identity bar's emblem reads `kept copy` and carries no transport warning. The same page and version opened again focuses the tile already showing it. Like a saved source, it is a node in the focused pane's graph and the open is recorded in history. The panel's `Read kept page` rows open this tile, and the in-pane article is gone.
  - **Readings built and not ruled.** Request results and the paused reason show on the graph pane's own notice line, since published controls carry no text. The tab is titled `Kept links` and has its own `Refresh kept pages` button. Kept text is held in memory for the session only; a restored kept copy tile with no text shows `This kept copy is not loaded. Search kept pages to open it again.` The kept copy carries an `Open original address` link. The search is offered while keeping is paused too, and then answers with no rows.
  - **The search lane (D60).** `Search kept pages` is a palette row worded by the pane's offer and shown only while the active pane publishes a search or follows one that does. It opens an Omnibar lane (`OmnibarMode::PaneSearch`) that asks the pane on every change of the text and lists its rows (`Suggestion::PaneRow`: title, and the address under it) under one status line: the answer's summary, or the refusal. Enter or a click activates the row, and the lane closes when the pane accepts. Once per wake the shell checks the offer: a changed revision is adopted and the same text asked again. When the pane closes the lane stays open with `The pane closed.` and no rows, as the Captured pages lane does when its source goes. Text typed in the lane stays out of command history ([pane_search_arms.rs](../src/app/pane_search_arms.rs)).
  - **The Kept pages panel is gone.** Its view, its button in the graph pane's bar, `toggle_kept` and its stylesheet are removed; what is left of `kept::Panel` holds the pages and the keeping state for the controls and the search. Of the inner toolbar, `Graph history`, the co-op toggle and `Record actions` remain.
  - **More readings built and not ruled.** With an empty summary the lane's status line shows the offer's label (`Kept pages`). `The resident's read limit excluded some kept material.` rides on the search summary. Locking the profile clears the lane's rows and leaves it open. A pane that comes back does not revive a lane that lost it.
- 2026-12-13: Merged with `main` a second time.
  - **What the branches hold.** `synthesis-merge` holds Turnstone `main` at `f50a8ea2`, `synthesis-lifts` holds Graphshell `main` at `ad38bfa1`, `synthesis-drawer` holds Mere `main` at `3def854ec`. Turnstone `main`'s lock now names those two commits, so the two-version split of `mere-surface-api` from 2026-12-12 is gone.
  - **Sign-in memory.** `main` ruled that a sign-in is remembered until close only when the engine says whether a server or a proxy asked (`is_proxy` is now `Option<bool>`). The rule lives in the Ask: `DecisionAsk::may_remember_credentials`, the band's button reads `Ask each time` and is disabled, the toggle refuses, and the answer sends `remember_for_process: false`. `main`'s edits to `UserAgentDecisionState` and the decision card are dropped with those types, which Asks retired.
  - **Typed text.** `main` moved text input routing to `src/shell/text_input.rs`; it reads the focused Ask where it read `user_agent_decision`.
  - **Settings.** 40 rows. `main`'s nine document history rows sit after the Omnibar rows; the drawer, Map label and Overview rows are kept.
  - **Cambium.** `main` gave retained surfaces `poll`; `ContainedSession` forwards it like the other calls.
  - **Map captions.** `main`'s `set_grammar_labels_at_rest` is a switch a host sets (the viewer's host panel does). The branch's few-in-view rule is a different rule and stays; native Turnstone does not set the switch.
  - **Checks on the merged trees.** Turnstone lib tests 1913 passed, 0 failed, 17 ignored. Graphshell: `cambium` 508 passed, `mere-cartography` 770 passed and 17 ignored, `control-tokens` and `mere-view` pass. Clippy, the app build and the headed runs are in the receipts.
- 2026-12-13: D61 to D64 recorded and built on `synthesis-merge`, not yet on `main`.
  - **A kept copy reads its text again (D61).** The kept copy address now names the resident graph that kept the page: `mere://kept-copy/<version>?address=<page address>&domain=<resident domain>`, both pairs required, in that order; the one-pair form is refused. A kept copy tile with no text held (after a restart) starts one read for its address, however many tiles wait on it: a thread opens that domain's route, reads the kept pages once the way `Kept links` does (the two share `open_graph`, `read_pages` and `close` in [kept_links.rs](../src/resident_graph/kept_links.rs)), picks the page at the version asked for, which need not be its current one, and reports back ([kept_copy_read.rs](../src/resident_graph/kept_copy_read.rs), [kept_copy_reading.rs](../src/shell/kept_copy_reading.rs)). The tile stays in its loading state while it waits. When no text comes back the tile says why, under `Kept copy of <address>` and above the `Open original address` link: `The resident that kept this page could not be reached. Reload to try again.` with the reason on its own line, or `The resident no longer holds this version of the page. Search kept pages to open what it holds now.`, with `The resident's read limit excluded some kept material.` added when the answer was cut. `Reload` on a tile that failed reads again.
  - **Drawer button (D62).** The Regular bar shows the same `Drawer` button as the compact bar, before `Panes`. The Tiny and Wide bars are unchanged.
  - **One Overview per space (D63).** Overview's pane kind is one per space in the registry, so every way of summoning it reveals the one the space has, on the Stage or in the drawer. `Show history` and `Show downloads` reveal it, put their own section at the front when it was not composed, and scroll there; the rest of the composition is left alone ([app_show_section.rs](../src/app/pane_arms/app_show_section.rs)).
  - **A hidden Ask never holds the keys (D64).** An Ask's anchor counts as drawn when it is a window, or a tile whose page is the front tab of its stack. A new Ask takes the keys only when its anchor is drawn; `Focus` on an anchor that is not drawn is refused; after every action and update the keys are brought in line, so an Ask whose tab goes behind another gives them up and stays queued, and an Ask whose tab has just come forward takes them when no other Ask holds them and the address line is closed ([ask_arms.rs](../src/app/ask_arms.rs)). This holds for every kind of Ask on a tile, not only permission and sign-in. A tab behind another with an Ask waiting shows Cambium's `Attention` tab mark (`!`, announced `Needs attention`).
  - **Readings built and not ruled.** The address carries the resident domain rather than a saved table beside the session. `Reload` on a kept copy that holds its text shows the held text and asks nobody, since a version's text cannot change. A failed read is remembered only until the tile next opens. An answer that is not kept pages at all (no graph attached, the wrong graph) reads as not reached; keeping paused or no pages reads as no longer held. On the Regular bar the Drawer button is not drawn while the drawer is docked with a tool open, since it would have nothing to do; with no drawer tool open it opens Inspect. A saved layout that already holds two Overviews in a space loads both, and the commands go to the first in layout order. The waiting mark reuses the tab strip's existing `Attention` mark instead of a new one; the chrome's `Tabs` rail does not carry it. An Ask for a page with no tile at all (the open question under D52) still shows nowhere, and now cannot take the keys.
  - **Checks.** Built on O-PC (`cargo check --lib --tests` clean) and tested on iMac-M4, because O-PC's build slots were held by other sessions all evening: lib tests 1937 passed, 0 failed, 14 ignored; `cargo clippy --workspace --all-targets` exits 0. Ten older Ask tests that opened an Ask on a page in no tile now open the page in a tile first. On O-PC afterwards: lib tests 1941 passed, 0 failed, 17 ignored; the app builds; `drawer_dock`, `overview_drawer`, `overmap_o3` and `facet_fork` pass headed; the Regular bar's Drawer button was pressed in an 800 px window and opens and closes the overlay. Not seen in a window: the waiting mark, a hidden Ask, a restored kept copy (it needs a resident). See the receipts.
- 2026-12-13: D65 to D68 recorded. D66, D67 and D68 built on `synthesis-merge`, `synthesis-lifts` and `synthesis-drawer`, not yet on `main`. D65 is started and waits on a question.
  - **Map label switch (D66).** `Label every node when few are in view` is a Settings toggle, `chrome.map.label_all_when_few`, directly after the label budget row, stored unset while it is on ([map_labels.rs](../src/settings_provider/map_labels.rs); pandect `map_label_all_when_few`). Turnstone passes it to each Map beside the budget (`Canvas::set_labels_all_when_few`, on by default in `mere-cartography`). Off, only the nodes the attention grammar labels are captioned at any count; the budget caps captions either way and 0 shows none.
  - **Held visits reach the facet (D67).** A session open asks the history actor for what the store holds (`TrailCommand::ReadAccessRecords`); the actor answers with `Update::StoredVisits` and the app appends to each node's facet the visits it lacks, through the path a live visit takes ([facet_backfill.rs](../src/trail_memory/facet_backfill.rs)). Nothing waits on the store at open. This replaces the line under Held visits (D51) above that says such a visit does not reach its node's facet.
  - **Rail on by default (D68).** `ChromeLayout::default()` has the Rail on, and a layout file that lacks the field loads with it on ([chrome_layout.rs](../src/chrome_layout.rs)). `Show Rail` reads on by default.
  - **Co-op run on the iMac (D65), first step.** On iMac-M4 the branch builds `turnstone`, `djinn` (`passphrase-fd`) and the two fixtures through that machine's build wrapper, and a Turnstone window presents from an ssh session. The baseline did not run: `freeze.py` asserts the Graphshell checkout is at the commit Turnstone's lock pins (the branch is not), asserts no compiled path supplier outside the repository (the test clones are patched to each other), and runs cargo itself, which that machine's build rules forbid; `run.py` needs `freeze.py`'s `build-inputs.json` and signed bundle. Mark was asked how to get past that (a look-only runner beside the harness, a branch mode in `freeze.py`, or waiting for the merge).
  - **Readings built and not ruled.** D66: the switch is on in `mere-cartography` itself, so other hosts are unchanged. D67: a visit with no node, or whose node is gone or in a graph that is not open, is skipped, and a closed graph's visits are copied when its session opens; a facet that a peer replaced or removed gets its visits back at the next open while the node exists, since nothing in Turnstone removes a visit on purpose today (a later forget command would have to stop this copy); the facet has no size cap and the copy adds none; the answer is applied to whatever graphs are open when it arrives. D68: `chrome-layout.json` is written whole, so anyone who has ever saved a layout has an explicit off and keeps it; only a missing file or a missing field turns the Rail on.
  - **Checks.** Lib tests 1945 passed, 0 failed, 17 ignored on O-PC; 1941 passed, 0 failed, 14 ignored on iMac-M4; `cargo clippy --workspace --all-targets` exits 0 on iMac-M4; `house line-ceiling` exits 0. Headed on O-PC with the Rail showing: `drawer_dock`, `overview_drawer`, `overmap_o3`, `facet_fork` pass. Not seen in a window: the new Settings row, a Map with the switch off, a held visit reaching a facet. Pointer scenarios with points near the left edge were not rerun; see the receipts.
- 2026-12-14: the branches moved onto the Cambium split. Main moved the toolkit out of Graphshell into the `cambium` repository that day. The three branches are merged with the mains Turnstone's lock pins (Turnstone `98a4fd0e`, Graphshell `4b759b56`, Mere `3a42b868`), and a fourth branch, `synthesis-toolkit` on Cambium `42736a78`, holds the toolkit changes that were on `synthesis-lifts`. Not on `main`.
  - **Toolkit changes carried to Cambium.** Published controls (D46), the published search (D56) and `ReadIdentity`, thirteen files, went over as a patch; their imports name `surface_api`. The `mere-view` edits followed main's move to `host/crates/views/mere-view`.
  - **The bar in main's responsive row (D69).** Main rebuilt the bar as one list of icon commands that fold into `Panes` when the row runs short ([toolbar.rs](../src/chrome_view/toolbar.rs)). The branch's bar rulings are in that list: the Drawer button on compact and regular bars (D54, D62), the wide bar's `Show history` button and no Trail button (D47), and Inspect on a wide bar with the Rail off.
  - **Readings built and not ruled.** The row draws icons only, so the Drawer button uses the Inspect glyph and `Show history` the Trail glyph. The address zone's drag strips show only while every command has its own button: on a tiny or collapsed bar, or once the row displaces a command, the location takes the room (main's test asks for 132 px of address at 420 px, and the strips took 4). Main recorded its responsive-row ruling as D34; it is D69 here.
  - **Checks.** Lib tests 1955 passed, 0 failed, 17 ignored on O-PC; 1951 passed, 0 failed, 14 ignored on iMac-M4; `cargo clippy --workspace --all-targets` exits 0 on iMac-M4; Cambium's `cambium` lib 514 passed on iMac-M4. Headed on O-PC: `drawer_dock`, `overview_drawer`, `overmap_o3`, `facet_fork` and scratch `regular_drawer` pass. Receipts under "Onto the Cambium split".
  - **Co-op run (D70).** Ruled the same day: the run waits for the merge, so nothing more is built for D65 on the branch. The baseline at pinned commits is a step of the final merge.
  - **Paper fallback (D50).** Mark answered its sixteen forks the same day and it was filed as two plans on their mains: Cambium `a83965fc` (`cambium:paper-fallback D1` to `D16`) and Genet `8830840b` (page defaults). Nothing is built. It is not part of this merge; P5 item 3 points at both.
