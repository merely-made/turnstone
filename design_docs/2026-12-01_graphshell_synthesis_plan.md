# Turnstone and Graphshell synthesis: the authored reference browser

**Date:** 2026-12-01
**Status (2026-12-31):** In progress. P5a specifies the working Forme on Map (D130). P5b specifies local overlap, layer choices and the citation desk. P5c describes layer navigation and inspection (D131–D132). P5d follows evidence and edits across apps. D36–D43 settle application and host ownership, platform coverage, renderer delivery, physics execution, inline block editing and the scope of the code review. D44 separates Graphshell's workspace from Turnstone's adoption. D45–D57 cover tool placement, Memory and its lifecycle, shared readings, protocol tests and the provisional viewer target. D58 makes Turnstone an authored Graphshell application. D59–D64 settle the audit dispositions. D65–D68 define browsing layers. D69 separates keeping a clip from inserting it into a note. D70–D92 settle repeated opening, tear-out and takeover, layout editing, constrained splits and limits. D93–D97 distinguish the current page from graph selection. D98–D123 carry over the synthesis branch's rulings on visits, Asks, kept pages and the drawer. D124–D129 cover the base pane, reading tabs and navigation across arrangements. Both hosts now select an Incipit application and share the outer pane model, Roster and layout record. Full document and provider convergence remains open. P1 landed. P0 and P2–P6 have partial implementations. P7–P12 specify the unified application, delivery, performance and code quality work. A running Graphshell page is evidence for its suppliers, not a Turnstone release.

**Scope:** One authored Turnstone application using the common Graphshell runner on the desktop, in a browser tab, installed as a web app and in Turnstone Companion. The hosts supply different capabilities. A person gets the same graph, workbench, commands, document lifecycle and permission decisions wherever those capabilities are available. A browser-local session works without an installation, login, remote server or native peer. The lightweight site viewer remains a read-only composition, not a second application.

This plan owns product convergence and cross-host acceptance. The [host plan](2026-10-28_graphshell_host_plan.md) owns N1/N2, the H5r extension and the T4/T7 route and viewer obligations. The [tree inventory](2026-09-27_graphshell_tree_migration_inventory.md) is a source of behaviors to preserve, not the destination architecture. Phase numbers name work and its tests, not a release order.

Keep compact findings here. The plan's [receipt history](archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md) holds run notes; captures and heavy evidence stay under `Code/testing/turnstone/` ([policy](DOC_POLICY.md) §8 and local addendum).

## Decisions

- **D1. resident records publish through `ContextIndex` (Mark, 2026-12-01).**

Mark, 2026-12-01, asked whether P3's side-channel (`ExternalRecordMirror`, keyed by `"invited"` or `resident:<domain>`) should stay: "Extend ContextIndex". A resident or invited pane's focused record is published per pane like every other pane's context, and the mirror is deleted. A provider's session hands the record over through Cambium's contract (D4), shaped as D7 says.

  Links: area panes · plans graphshell-synthesis P3 · summary external records publish through ContextIndex, not a second channel

- **D2. Graphlets shows real subgraphs (Mark, 2026-12-01).**

Mark, 2026-12-01, asked what Roster's Graphlets tab shows: "Real subgraphs". The connected-components rows are removed; the tab reads `incipit::roster::build_subgraph_rows` once Turnstone has a subgraph source, and is empty until then.

  Links: area roster · plans graphshell-synthesis P4 · summary Graphlets lists subgraphs, never computed components

- **D3. the Utility Drawer holds the plan's tools only (Mark, 2026-12-01).**

Mark, 2026-12-01, asked whether the nine kinds P2 placed in the drawer stay: "Plan's five only". `Inspect`, `Arrange`, `Trail` and `Resource neighborhood` open in the drawer, with `Relationships` when it is a pane kind; `Settings`, `Gloss`, `Transcript`, `Device receipts` and `Frozen projection` open beside the focused pane. Placement is a property of the pane's registry entry.

  Links: area panes · plans graphshell-synthesis P2 · summary drawer membership is Inspect, Arrange, Trail, Relationships, Resource neighborhood

- **D4. sessions publish records through Cambium's surface contract (Mark, 2026-12-01).**

Mark, 2026-12-01, asked where a provider's session hands its record to the app, a Turnstone-side outbox or Cambium's contract: "Cambium contract method". `cambium::RetainedSurfaceSession` gains an additive provided method and Cambium a host-neutral record type, so every host's sessions can publish context; Turnstone's shell reads it into `ContextIndex` per pane (D1).

  Links: area panes · amends graphshell-synthesis D1 · plans graphshell-synthesis P3 · summary a session's published record is part of Cambium's surface contract

- **D5. the tab is Subgraphs; folds first, then forme-tree subgraphs (Mark, 2026-12-01).**

Mark, 2026-12-01, asked which source feeds the tab, folds by membership relation or incipit's `SubgraphRef`: "I do wonder if graphlets weren't obviated… but i'm down with both, 3". They were: Mere's `TERMINOLOGY.md` retired *graphlet* for *subgraph* on 2026-09-05, so the tab is named `Subgraphs`. It lists folds (the grouping in `ports/graphshell/src/web_tree/grouping.rs`, lifted to `graphshell/host`) as its first section, and `SubgraphRef` rows through `build_subgraph_rows` as a second through `SessionSubgraphs` on the pane’s bound runtime (D59).

  Links: area roster · amends graphshell-synthesis D2 · plans graphshell-synthesis P4 · summary Subgraphs lists folds, then forme-tree subgraphs

- **D6. lifts go into the existing host crates (Mark, 2026-12-01).**

Mark, 2026-12-01, asked to ratify where P0's lifts landed and place the remaining five: "Ratify, same for the rest". Pure graph operations go in `incipit` or `graphshell-host`, Cambium views beside `cambium`; there is no `graphshell-ops` crate.

  Links: area stack · plans graphshell-synthesis P0 · summary lifted modules fold into existing host crates

- **D7. `SurfaceRecord` carries `id`, `title`, and `DetailSection`s (Mark, 2026-12-01).**

Mark, 2026-12-01, asked what shape D4's host-neutral record takes: "SurfaceRecord over DetailSection". `RetainedSurfaceSession::published_record(&self) -> Option<SurfaceRecord>` (`graphshell` `10a0a051`) carries `id: Option<String>`, `title: String`, and `sections: Vec<DetailSection>`, forwarded by `RunnerSurfaceSession::with_record` and `ContainedSession` so any host inspector can render a session's focused record without coupling Cambium to `chirograph::PortableCardV1`.

  Links: area panes · amends graphshell-synthesis D4 · plans graphshell-synthesis P3 · summary `published_record` returns `SurfaceRecord { id, title, sections }`

- **D8. Overview replaces Gloss in UI labels and scenarios (Mark, 2026-12-01).**

Mark, 2026-12-01, asked how P2 should resolve `Gloss` vs. `Overview` and the ten `.scn` scripts invoking `act Open Gloss pane`: "(Recommended) Update the .scn scripts and display labels to Overview in P2 (retire 'Open Gloss pane' cleanly)". P2 renames the user-facing display label and palette action to `Overview` (`Open Overview`) and updates the `.scn` scripts in the same cut, keeping no `Open Gloss pane` alias while preserving serialized `turnstone.gloss` schema/kind tags.

  Links: area panes · plans graphshell-synthesis P2 · summary Overview replaces Gloss in display labels and the ten .scn scripts; no action alias

- **D9. a page is mounted in a tile; a tab is only a handle (Mark, 2026-12-02).**

Mark, 2026-12-02, asked which nouns the browser-facing UI uses for the thing called document, node, reading, tile, tab, page, source and member: "I think the idea is that it's a recursive tiling system, the workbench. It doesn't have to say “workbench tile”, but tile makes more sense than a tab, especially since the tab doesn't always have to be present (could think of alternate ui). I like page and tile. A tab is a handle, not a content view mounted on a window or pane (a tile)". A *page* is what is loaded; a *tile* is the content view the workbench mounts in a window or pane; a *tab* names only the handle, where a tile shows one. Commands say `tile` (`New tile`, `Close tile`, `Next tile`), never `workbench tile`. `Node` stays Map's word and `source` the word for a kept page (Claude's reading, not ruled).

  Links: area chrome · plans graphshell-synthesis P2 · summary page is the content, tile is where it is mounted, tab is only a handle

- **D10. the pill shows the address (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what the top bar shows, where today it shows title crumbs and the address sits in the bottom status row: "Address in the pill". The centre pill shows the focused tile's address, the title moves to the tile's identity bar, scope ancestry opens from the Up arrow, and the bottom row is free for a hovered link's target and load status.

Refines [Unified UI](#unified-ui-specification) §1.

  Links: area chrome · plans graphshell-synthesis P2 · summary the centre pill shows the focused tile's address

- **D11. suggestions follow focus; the default Enter action is a mere's setting (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what plain text in the Omnibar does, where today it searches the graph only, and was offered graph results first with a final web-search row sent to a provider chosen in Settings (none by default): "1, unless on a tile, then web search first. The suggestions should pop up depending on what is in focus when you click the omnibar." The Omnibar orders its suggestions by what held focus when it opened: from a tile, web search leads; from Map or any other surface, graph and saved-source results lead and the web row comes last. Refined the same day: "the default enter action should be settable. A woodshed mere wouldn't web search by default, but a turnstone mere might." What Enter does with plain text is a setting a mere carries, so the focus ordering above is one mere's default and not the rule for all: a Woodshed mere can keep Enter on its own graph while a Turnstone mere sends it to the web from a tile. Nothing is sent until a provider is chosen (Claude's reading of option 1; with none chosen the web row offers to choose one). Where the setting is stored and its values are not ruled.

  Links: area chrome · plans graphshell-synthesis P2 · summary Omnibar suggestions are ordered by the focused surface; the default Enter action is set per mere

- **D12. the full conventional shortcut set (Mark, 2026-12-02).**

Mark, 2026-12-02, asked which shortcuts Turnstone carries beyond `Ctrl+L`, `K`, `R`, `F`, zoom, `Alt+←/→` and `Ctrl+Shift+T`: "Full conventional set". Added: `Ctrl+T` (new tile, opening the Omnibar), `Ctrl+W` (close tile), `Ctrl+Tab` (next tile), `Ctrl+N` (new window), `Ctrl+D` (keep page), `Ctrl+H` (Trail), `Ctrl+J` (downloads) and `F5` (reload). One table serves canvas and page focus.

  Links: area chrome · plans graphshell-synthesis P2 · summary browser-conventional chords for tiles, windows, keep, Trail, downloads and reload

- **D13. Ctrl+L navigates the focused tile, Ctrl+T opens a new one (Mark, 2026-12-02).**

Mark, 2026-12-02, asked how the two chords differ, where a typed address always visited a node in the focused Map and only a clicked link navigated in place: "L in place, T new tile". With a tile focused, an address committed from `Ctrl+L` navigates that tile; `Ctrl+T` always opens the address in a new tile. From Map both add a node. The card said “as a clicked link does”, and a clicked link adds a node, so Mark was asked what a typed address does to the Map: “Same node, history grows”. The tile's node takes the new address under a typed transition (`Canvas::navigate_member`), Back returns to the page left behind, and that page is in the node's history and Trail, not a node in Map. Addresses with their own opening rules (saved sources, local recordings, retained clips, Titan, place-held documents) open as they did (Claude's reading, not ruled).

  Links: area chrome · amends graphshell-synthesis D12 · plans graphshell-synthesis P2 · summary a typed address reuses the focused tile from Ctrl+L and opens a new tile from Ctrl+T

- **D14. Next tile follows layout order (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what order `Ctrl+Tab` follows, where the Workbench has a layout order and no recency list: "Layout order, wrapping". `Next tile` walks `platen::Workbench::open_members()` and wraps; `Ctrl+Shift+Tab` walks it backwards.

  Links: area chrome · amends graphshell-synthesis D12 · plans graphshell-synthesis P2 · summary Ctrl+Tab walks tiles in layout order and wraps

- **D15. Ctrl+J opens Overview at Downloads (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what `Ctrl+J` opens, where downloads are a read-only section of Overview: "Overview at Downloads". The chord summons Overview with its Downloads section in view; a dedicated place can follow the bar's downloads indicator.

  Links: area chrome · amends graphshell-synthesis D12 · plans graphshell-synthesis P2 · summary Ctrl+J summons Overview with Downloads in view

- **D16. the full page and tile rename table (Mark, 2026-12-02).**

Mark, 2026-12-02, asked which labels D9 renames, with `Open node in Workbench` on 95 lines of about 40 scenario scripts: "Full table". `Open node in Workbench` becomes `Open in tile`, `Close workbench tile` `Close tile`, `Reopen closed reading` `Reopen closed tile`, `Reading tabs` and `Reading tiles` `Tabs` and `Tiles`, `Read document` `Read page`, `Show document in map` `Show page in Map`, `Keep node` and `Keep document` `Keep page`, `Find in document` `Find in page`, `Documents` `Pages`, and the `Reveal … document in Map` rows `Reveal … page in Map`. Scripts change in the same cut with no aliases (as D8). `Open document` (a Knot file), `Toggle live content` and Map's `node` keep their words.

  Links: area chrome · draws on graphshell-synthesis D9 · plans graphshell-synthesis P2 · summary user-facing labels say page and tile; scenario scripts follow without aliases

- **D17. Close tile closes the active tab (Mark, 2026-12-02).**

Mark, 2026-12-02, asked which tile `Ctrl+W` closes when the tab in view differs from the node selected in Map, where it closed the Map-selected node's tile and a test pinned that: "The active tab". `Close tile` closes the tab the Workbench shows (the pane's own published member) and falls back to Map's selection only when the Workbench has published none. `Next tile` and `Previous tile` read the same active tab.

  Links: area chrome · amends graphshell-synthesis D12 · plans graphshell-synthesis P2 · summary Close tile closes the tab in view, not Map's selection

- **D18. Enter on plain text is one setting per focus (Mark, 2026-12-02).**

Mark, 2026-12-02, asked how D11's default Enter action is stored, where Turnstone has an application settings store and plain text only filtered graph nodes: "One setting per focus". Two application settings, `omnibar.enter.page` (Enter from a focused page) and `omnibar.enter.map` (Enter from Map or a pane), each `graph` or `web`. Turnstone ships `web` from a page and `graph` from Map; another host ships its own. The leading suggestion row follows the setting, so what Enter does is the top row. A typed address leads from a page whatever the setting (Claude's reading, not ruled).

  Links: area chrome · amends graphshell-synthesis D11 · plans graphshell-synthesis P2 · summary omnibar.enter.page and omnibar.enter.map choose graph or web for plain text

- **D19. web search is a preset or a custom template, none by default (Mark, 2026-12-02).**

Mark, 2026-12-02, asked how the web-search provider is chosen, where nothing is sent until one is: "Presets plus custom template". `omnibar.search` chooses None (the default), DuckDuckGo, Brave, Kagi, Startpage, Wikipedia or Custom; Custom reads a URL template with `%s` from `omnibar.search.template`. The preset list is one data table. With None the web row opens Settings and sends nothing.

  Links: area chrome · amends graphshell-synthesis D11 · plans graphshell-synthesis P2 · summary omnibar.search picks a preset or a custom %s template; nothing is sent until chosen

- **D20. the pill warns on an unencrypted address only (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what the trust mark says while Turnstone holds no certificate facts from its engines, only the scheme and Gemini's pinned-certificate state: "Warn on unencrypted only". `http` and other plaintext schemes show `Not encrypted` beside the address, `https` shows nothing, Gemini shows its pinned state, and local and `mere` addresses show `Local`. A mark for a verified certificate waits on engine certificate facts.

  Links: area chrome · amends graphshell-synthesis D10 · plans graphshell-synthesis P2 · summary the pill marks plaintext, Gemini pin state and local addresses, and stays silent for https

- **D21. a right-click opens a small context palette at the pointer (Mark, 2026-12-02).**

Mark, 2026-12-02, asked how a right-click on a link offers its commands, and was offered link rows leading the centred palette or a small menu at the pointer: "We’ve already done 2 before, might be something to resurrect. The idea was you could right click and get a small command palette with a search bar, which you could add/remove commands to/from. I still like that context palette idea". A right-click outside Map opens the command set as a small palette at the pointer: a search field, the commands for where it opened, then the kept ones, then recent ones, each keepable and droppable. On a link its rows lead: open in a new tile, copy address, keep. The earlier form is the web port's product menu ([commands.rs](../ports/graphshell/src/web_tree/product/commands.rs)); native Turnstone holds the same `CommandSet`, `CommandChoices` and `MenuSession` behind the centred `>` lane.

  Links: area chrome · plans graphshell-synthesis P2 · summary right-click opens a searchable, keepable context palette at the pointer, link rows first on a link

- **D22. the Omnibar settings live in pandect (Mark, 2026-12-02).**

Mark, 2026-12-02, asked where the four Omnibar settings of D18 and D19 are stored, where Turnstone's settings are the typed `ApplicationSettings` in Mere's `pandect` and the alternative was a Turnstone-owned file: "In pandect, in Mere". Four optional fields on `ApplicationSettings`; unset means the host's shipped default, so Turnstone ships `web` from a page and `graph` from Map and another host ships its own. Turnstone's Settings page describes and applies them. This rules one edit and push in Mere.

  Links: area chrome · amends graphshell-synthesis D18 · amends graphshell-synthesis D19 · plans graphshell-synthesis P2 · summary the four Omnibar settings are optional ApplicationSettings fields in pandect

- **D23. the address line opens holding the address, selected (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what the address line holds when it opens from a page, where it opened empty and hid the pill's address: "The address, selected". The Omnibar gains a whole-text selection: typing or Backspace replaces it, an arrow key drops into it for editing, and suggestions stay closed until the text changes.

  Links: area chrome · amends graphshell-synthesis D10 · amends graphshell-synthesis D13 · plans graphshell-synthesis P2 · summary Ctrl+L and the pill open the line with the page's address selected

- **D24. the browser chords are rebindable (Mark, 2026-12-02).**

Mark, 2026-12-02, asked whether the 13 browser chords stay a fixed table, where `OmnibarConfig.shortcuts` already models rebindable chords for `Ctrl+L` and `Ctrl+K`: "Rebindable, same defaults". The table becomes the default value of a chord config beside the Omnibar shortcuts; a person can rebind or unbind each chord, the shell reads the config, and the Settings page lists them.

  Links: area chrome · amends graphshell-synthesis D12 · plans graphshell-synthesis P2 · summary the D12 chords are a config with the built table as its default

- **D25. six more labels leave document (Mark, 2026-12-02).**

Mark, 2026-12-02, asked whether the six labels outside D16's table change: "Apply that table". `Document connections` becomes `Page connections`, `Document graph navigation` becomes `Map navigation`, `No arranged documents` becomes `No tiles`, `Search document graph` becomes `Search this map`, `Address or search document graph` becomes `Address or search this map`, and `Unavailable document` becomes `Unavailable page`, across `src`, `tests` and `scenarios` with no aliases.

  Links: area chrome · amends graphshell-synthesis D16 · plans graphshell-synthesis P2 · summary six remaining document labels become page, tile and map wording

- **D26. the address line holds whatever the pill shows (Mark, 2026-12-02).**

Mark, 2026-12-02, asked when the line opens holding the address, where a headed run found that only a clicked live page counted as a page: after a typed address focus returns to Map, and a tile whose page failed or is not live focuses as a pane, so the pill showed an address and the line opened empty: "Whenever the pill shows one". `Ctrl+L` or a click on the pill opens the line holding the pill's address, selected, from Map, a tile or a live page.

  Links: area chrome · amends graphshell-synthesis D23 · plans graphshell-synthesis P2 · summary the address line opens holding the pill's address from any focus

- **D27. Enter replaces the page the pill names (Mark, 2026-12-02).**

Mark, 2026-12-02, asked which focus makes Enter navigate the current node in place and take the page default for plain text, where only a clicked live page did and a focused tile and Map both added a node: "Also Map with a node selected". Whenever the pill shows an address, a committed address or web search replaces that node's page with history growing (D13) and plain text takes the page default (D18). Adding a node takes `Ctrl+T` or an empty selection. Focus returns to where the line opened from.

  Links: area chrome · amends graphshell-synthesis D13 · amends graphshell-synthesis D18 · plans graphshell-synthesis P2 · summary a committed address replaces the pill's node from Map, a tile or a page

- **D28. Cambium's cause cap is a limit the host sets (Mark, 2026-12-02).**

Mark, 2026-12-02, asked how to resolve Cambium recording at most 8 causes per decision, where Settings' pane-wide flush, style, layout and paint records carry one cause per row and the four Omnibar rows took them from 7 to 11, failing two reactive tests that assert zero omissions: "Cap becomes a host-set limit". A Cambium producer carries a cause limit, default 8, that the host sets; the composition queue reads it. Turnstone's Settings pane and frame scope set it to cover what they record, and the tests keep asserting zero omissions. This rules one edit and push in Graphshell.

  Links: area diagnostics · plans graphshell-synthesis P2 · summary the reactive cause cap is a per-producer limit a host sets, default 8

- **D29. chord rebinds live in a pandect map (Mark, 2026-12-02).**

Mark, 2026-12-02, asked where a person's rebinds of the 13 browser chords live: "A map in pandect". `ApplicationSettings` gains `key_chords`, a map from command id to chord text such as `ctrl+l`; a missing entry means the host's default and an empty one means unbound. The Settings page edits it. This rules one more edit and push in Mere.

  Links: area chrome · amends graphshell-synthesis D24 · draws on graphshell-synthesis D22 · plans graphshell-synthesis P2 · summary chord rebinds are a command-id to chord-text map on ApplicationSettings

- **D30. Keep on a link adds a kept node to Map and opens nothing (Mark, 2026-12-02).**

Mark, 2026-12-02, asked what Keep does on a link, which is not a node yet (the status row calls it a prospective node) while `Action::KeepNode` only marks a node that exists: "Kept node on Map, no tile". The link's page is minted as a node off the page it was on, with the traversal edge, and marked kept. Nothing is fetched and no tile opens until the node is opened; focus and Map's selection stay where they were. The alternatives were a tile opened behind, opening and keeping, and no keep row on links.

  Links: area chrome · amends graphshell-synthesis D21 · plans graphshell-synthesis P2 · summary Keep on a link mints a kept node off its page, with no tile and no fetch

- **D31. a right-click on Map opens the pointer palette too (Mark, 2026-12-02).**

Mark, 2026-12-02, asked whether Map's right-click, which opened the centred command card on release because a right-press belongs to the canvas, should open the small palette at the pointer: "Pointer palette on Map too". One right-click behaviour everywhere; on Map it still opens on the release the canvas reports as a click, so right-drag select is unchanged. `Ctrl+K` keeps the centred card.

  Links: area chrome · amends graphshell-synthesis D21 · plans graphshell-synthesis P2 · summary Map's right-click opens the pointer palette on release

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

- **D34. One responsive row (Mark, 2026-12-13).**

“Keep the app mark left, after any traffic lights, then compass → omnibar → actions → native buttons where present. Hide the mark first under pressure.” Use icons with hover and focus labels and accessible names. Fold actions into labeled overflow, then “Collapse the omnibar to a search/address button that opens the full-width editor. Preserve a visible warning for insecure pages.” This refines D10 and applies D20 at the top and bottom. Window controls stay in the frame.

  Links: area chrome · draws on graphshell-synthesis D10 · draws on graphshell-synthesis D20 · summary protect the location and trust warning before overflowing commands

- **D35. One portable Turnstone, including the editable web app (Mark, 2026-12-18).**

Mark: “I don’t want to maintain two separate apps.” The port moved here “to give this specific ability to turnstone and make the two codebases one, taking the wheat and tossing the chaff.” On the unified application: “Let’s expand the synthesis plan to cover all of this, including the code quality work.” Outcome: refines the earlier native-first deferral in [host D2](2026-10-28_graphshell_host_plan.md#graphshell_host-d2-native-turnstone-first-then-the-browser-extension-2026-11-14) and applies D6 and host D3. The browser runs Turnstone itself. Retiring the reference app requires preserving its useful behavior in one readable implementation, including a full web workspace in addition to the embedded viewer.

  Links: area product · draws on graphshell-synthesis D6 · amends graphshell-host D2 · plans graphshell-synthesis P6 · summary one portable application owns desktop and browser behavior and its code quality gates

Mark on D36–D39, in question order (2026-12-19): “Let’s go with the recommendations on all four.”

- **D36. The existing `turnstone` library is the application (Mark, 2026-12-19).**

Outcome: refines D35. Keep `turnstone` as the shared app library. Desktop and web entry points supply target-specific dependencies and startup. Companion mounts the same web application. A packaging crate may bind the library to its host; it never owns a second controller.

  Links: area product · draws on graphshell-synthesis D35 · plans graphshell-synthesis P7 · summary the existing turnstone library supplies the application to thin host entry points

- **D37. Link a real browser tab when a site cannot be read or embedded (Mark, 2026-12-19).**

Outcome: refines D35. With Companion and the appropriate grant, bind a real browser tab to a Turnstone tile. Without that capability offer an explicit external open. Offer an attached engine as the alternative for in-place viewing. A link to a tab does not embed its pixels or authorize capture.

  Links: area browsing · draws on graphshell-synthesis D35 · plans graphshell-synthesis P10 · summary link host tabs through Companion or offer external opening and attached engines

- **D38. Pair a writable session, not whole profiles (Mark, 2026-12-19).**

Outcome: refines D35 and applies user-agent taxonomy D20. The ordinary web app and Companion can each stand alone. Explicit pairing lets either follow the other's chosen writable session, with one writer per store. Pairing does not merge local stores or confer browser privileges.

  Links: area sessions · draws on graphshell-synthesis D35 · draws on user-agent-taxonomy D20 · plans graphshell-synthesis P8 · summary independent profiles may pair to follow a selected writable session

- **D39. Qualify native desktop, desktop and mobile web, and Companion (Mark, 2026-12-19).**

Outcome: refines D35. Cover native Windows, macOS and Linux, the full desktop and mobile web app including Safari on iOS and Chrome on Android, and Companion in Chromium and Firefox. Native iOS and Android applications are outside this acceptance matrix. The separate viewer obligations remain in force.

  Links: area testing · draws on graphshell-synthesis D35 · plans graphshell-synthesis P12 · summary qualify three native desktop platforms plus desktop and mobile web and both extension families

Mark on D40–D43, in question order (2026-12-19): “agreed”.

- **D40. Bundle both full-app renderers (Mark, 2026-12-19).**

Outcome: refines D36. Ship WebGPU and WebGL2 together in the editable web application, including Companion. Automatic fallback and offline recovery must not require a second renderer download. Measure the combined delivery cost. The separate T7 read-only viewer stays WebGL2-only.

  Links: area presentation · draws on graphshell-synthesis D36 · plans graphshell-synthesis P9 · summary one full-app bundle provides both renderers and offline fallback

- **D41. Share the GPU and move CPU physics and previews to a worker (Mark, 2026-12-19).**

Outcome: refines D36. In the editable web app, keep GPU work on the host renderer's device. Run CPU simulation and live projection previews in a worker, with bounded inline execution when the worker is unavailable. The host still owns the live view and decides which results apply.

  Links: area performance · draws on graphshell-synthesis D36 · plans graphshell-synthesis P11 · summary use the shared device for GPU work and a worker with bounded fallback for CPU physics and previews

- **D42. Edit guest blocks inline in Knot (Mark, 2026-12-19).**

Outcome: refines D35. Put the controls and preview at the selected Djot block in the existing Knot document surface. Keep one source buffer, selection, undo history, revision and save path. Unrecognized blocks remain editable as text.

  Links: area authoring · draws on graphshell-synthesis D35 · plans graphshell-synthesis P5 · summary Knot owns inline Djot guest block editing and preview

- **D43. Review cohesion throughout Turnstone (Mark, 2026-12-19).**

Outcome: refines D35. Review the whole application by responsibility, including modules outside the overlap with the imported port. Reunite scattered operations, split oversized owners and keep small modules that already express one useful concept. This does not mandate a top-level directory rewrite.

  Links: area quality · draws on graphshell-synthesis D35 · plans graphshell-synthesis P12 · summary review the entire application for cohesion while preserving useful small modules

- **D44. Rework the synthesis on both sides (Mark, 2026-12-19).**

  “yeah. so let's rethink the synthesis plan around that. what does that look like on both sides?”

  Scope: refines D6, D35 and D43. Account for the workspace embedded in
  native Turnstone as well as the imported port. Plan the shared pane
  environment in Graphshell and the user agent here. D36 still gives
  Turnstone one product owner. This is a direction for the plans, not
  approval of every proposed interface or a claim that code moved.

  Links: area stack · draws on graphshell-synthesis D6, graphshell-synthesis D35, graphshell-synthesis D36, graphshell-synthesis D43, graphshell:pane-workspace D1, graphshell:pane-workspace D2, graphshell:pane-workspace D3 · plans graphshell-synthesis P0, graphshell-synthesis P7, graphshell-synthesis P12 · summary Plan both the shared Graphshell workspace and Turnstone adoption

Mark on questions 9–12: “indeed”; on the full list: “the rest i accept the recommendations”. That confirms 9–13, 15 and 17. Questions 14, 16 and 18 have their own qualifications below. Question numbers map to D45–D54 in order.

- **D45. Show the activity rail on fresh interactive profiles (Mark, 2026-12-19).**

Outcome: refines D35. Show the rail when creating an interactive profile. An older profile missing the setting retains its hidden rail. Respect every explicit choice, including a fresh profile saved with the rail hidden.

  Links: area chrome · draws on graphshell-synthesis D35 · plans graphshell-synthesis P2 · summary show the rail on fresh interactive profiles without changing existing preferences

- **D46. Dock by remaining workspace width (Mark, 2026-12-19).**

Outcome: refines D3. Measure in logical pixels after chrome, visible rails and zoom. Dock a 320-pixel drawer if at least 580 pixels remain for the Stage. Otherwise overlay it without changing the person's rails.

  Links: area panes · draws on graphshell-synthesis D3 · plans graphshell-synthesis P2 · summary dock at 900 usable logical pixels and overlay below that width

- **D47. One Places / Co-op rail entry (Mark, 2026-12-19).**

Outcome: applies D3. Open beside the focused pane (rail placement superseded by D124). The entry does not add a drawer tool or change the active graph's sharing policy.

  Links: area panes · draws on graphshell-synthesis D3 · plans graphshell-synthesis P2 · summary open Places and Co-op beside the focused pane from one rail entry

- **D48. Put status filters with their tools (Mark, 2026-12-19).**

Outcome: refines D11. Keep the four navigation, search and command modes in the omnibar. Filter Place status in Places and pack status in Settings. Rename and Place text prompts belong in sheets attached to the requester, as do protocol and trust decisions.

  Links: area chrome · draws on graphshell-synthesis D11 · plans graphshell-synthesis P2 · summary filter Place and pack status at their destinations and anchor prompts to the requester

- **D49. Arrange asks the surface that owns the layout (Mark, 2026-12-19).**

Outcome: refines D32. Keep `MereView` rendering. The common Arrange tool displays available layouts and submits a typed request to the bound surface. The owner checks the target, revision and permission and returns the applied state or refusal.

  Links: area panes · draws on graphshell-synthesis D32 · plans graphshell-synthesis P3 · summary route typed layout requests to the bound graph surface

- **D50. Reconcile Trail with earlier tools for finding material again (Mark, 2026-12-19).**

“trail's scope has increased to the point that we should rename it.” Outcome: refines D3. Reconcile those earlier designs before choosing the broader pane's name. On local indexing plus live owner queries: “probably c makes sense in that regard.” This is the preferred design to examine, not approval of a name, a new service or automatic remote search.

  Links: area panes · draws on graphshell-synthesis D3 · plans graphshell-synthesis P3 · summary distinguish navigation trails from the broader task of finding and recovering material

- **D51. Distinguish both fold sources from explicit subgraphs (Mark, 2026-12-19).**

Outcome: refines D5. List native selection folds and active relationship folds, identifying each by origin. Explicit session subgraphs have their own section (D59). A fold is a view operation even if its members happen to match a subgraph.

  Links: area roster · draws on graphshell-synthesis D5 · plans graphshell-synthesis P4 · summary distinguish selection folds and relationship folds from explicit subgraphs

- **D52. A query derives a reading for multiple views (Mark, 2026-12-19).**

“a query would be an operation across all those tabs.” “a query computes a new derivation for them to use.” Outcome: refines D35. Make queries available across Roster. A filter or order set in Table must be usable by multiple other panes. Table is one editor and consumer. Neither a private Table operation nor adding a sixth tab answers that requirement. How a pane chooses to follow changes remains open.

  Links: area roster · draws on graphshell-synthesis D35 · plans graphshell-synthesis P4 · summary share a query derivation including filters and order across tabs and panes

- **D53. Keep reusable protocol harnesses with Graphshell (Mark, 2026-12-19).**

Outcome: applies D6. Move reusable peer and policy programs to Graphshell host tests or examples. Keep browser-specific integration checks in Turnstone. Retire the superseded fixture windows with their product paths covered.

  Links: area testing · draws on graphshell-synthesis D6 · plans graphshell-synthesis P6 · summary move reusable protocol harnesses to the host and retain browser integration checks here

- **D54. Derive delivery budgets from user waits and serving costs (Mark, 2026-12-19).**

“what people can load quickly on my webpage, or easy to serve and performant” and “we should probably figure out a better budget”. Outcome: refines D40. Reassess the viewer as well as the editable app. Price the first page, activation, deferred work and return visits separately. Retain the current T7 gates pending a measured replacement and a ruling on the targets.

  Links: area performance · draws on graphshell-synthesis D40 · plans graphshell-synthesis P11 · summary derive viewer and application limits from measured delivery and interaction costs

- **D55. Memory is the pane; Recall is an operation (Mark, 2026-12-19).**

Question 14: “Memory, i think. I do want to expose the full eidetic lifecycle. Recall would be an operation on it, no?” Outcome: refines D50 and amends D3's display name. Memory exposes capture, recall, retention, storage, consolidation, recovery and forgetting. Trail still means a path through visits. Rename the existing drawer pane in place.

  Links: area panes · draws on graphshell-synthesis D50 · amends graphshell-synthesis D3 · plans graphshell-synthesis P3 · summary Memory exposes the Eidetic lifecycle and Recall finds material within it

Mark on 16 and 18, in order: “16 and 18 i agree with the recommendations.”

- **D56. Views opened from one result follow it together (Mark, 2026-12-19).**

Outcome: refines D52 (16A). Share a derivation by default among views opened from its result. Opening the same underlying graph independently does not join that group. Detach copies the definition for independent editing. A source pin and a frozen result have separate meanings.

  Links: area roster · draws on graphshell-synthesis D52 · plans graphshell-synthesis P4 · summary link views by derivation identity and detach by copying its definition

- **D57. Calibrate the viewer for a 10 Mbit/s connection (Mark, 2026-12-19).**

Outcome: refines D54 (18A). Keep the page readable before activation. Use 3 s cold at 10 Mbit/s and 0.5 s warm as provisional viewer targets. Check the resulting critical payload estimate against field measurements before making it a release limit. The current T7 checks still apply. Budget the editable application separately.

  Links: area performance · draws on graphshell-synthesis D54 · plans graphshell-synthesis P11 · summary use the 10 Mbit per second viewer target provisionally and validate against field data

- **D58. Turnstone is the reference Graphshell application (Mark, 2026-12-19).**

  “they should be the same thing regardless, right? isn't that what a reference browser for the stack should be: an exercising of the stack components?”

  Outcome: refines D36 and D44. Apply Graphshell pane-workspace D4–D7
  (the full rulings are there). Keep one Turnstone library for browser
  behavior and branded launch. Ship one inspectable application definition
  that the normal Graphshell runner opens in either a branded or an
  equivalent general host. The stock interface and workflows are authored
  in that project. The host cannot assemble a parallel product in Rust.
  Personal customization and editing or forking a distributable project
  are different operations.

  Links: area stack · amends graphshell-synthesis D36, graphshell-synthesis D44 · draws on graphshell:pane-workspace D4, graphshell:pane-workspace D5, graphshell:pane-workspace D6, graphshell:pane-workspace D7 · plans graphshell-synthesis P7, graphshell-synthesis P12 · summary Run the authored Turnstone definition through the same Graphshell path as any application

### Audit rulings, 2026-12-20

Mark: “i'll accept the recommendations” on the four calls in the [case review](2026-12-20_dead_code_verdicts_brief.md). These rulings replace the affected verdicts. They do not certify implementation.

- **D59. One subgraph index per graph runtime (Mark, 2026-12-20).**

  Outcome: refines D5 and D51. Retire `GraphTree`. Use `SessionSubgraphs` with `build_subgraph_rows`. The graph supplies membership, the pane supplies its view. Preserve `TreeTopology`, `derive_topology` and `ProjectionLens` for Memory and Overview, with URL nesting as one option. Keep the per-origin pressure rules independent of the retired tree.

  Links: area roster · amends graphshell-synthesis D5, graphshell-synthesis D51 · plans graphshell-synthesis P3, graphshell-synthesis P4 · summary Use session subgraphs and retain the independent outline and pressure policy

- **D60. Keep interaction checks in Graphshell (Mark, 2026-12-20).**

  Outcome: new. Adapt `ux-events` in place for pane instance identity, open action IDs and actual completions. Turnstone's event stream is the first consumer. Check rejection, cancellation, late completion and provider replacement alongside success.

  Links: area stack · plans graphshell-synthesis P12 · summary Drive shared interaction checks from real Turnstone completions

- **D61. Arrange controls simulation (Mark, 2026-12-20).**

  Outcome: refines the initial choice to keep all four ambient simulations under one setting. “i'm ok with cutting them if we can do better”. The [simulation layers design](2026-12-20_simulation_layers_design.md) develops the model. The objective is “layers of physically simmed data entities that do or don't interact, not just three but a configurable amount of them”. People organize browsing by layer; each layer’s rules live in the Mere. Decorative demo loaders are not the model. Keep replacements contingent on capability, not on preserving the four names.

  Links: area stack · plans graphshell-synthesis P4, graphshell-synthesis P11 · summary Organize browsing into configurable simulation layers with rules in the Mere

- **D62. Bind saved views to their source (Mark, 2026-12-20).**

  Outcome: applies Graphshell W2. Adopt `LiveViewRecord`. A missing, refused or historical binding must not silently open against a current graph. Retire the competing arrangement store after session save verification, and the roster card family after useful details move to `SurfaceRecord`.

  Links: area panes · draws on graphshell-synthesis D7 · plans graphshell-synthesis P4, graphshell-synthesis P8 · summary Save source and cursor with view intent and preserve failed resolutions

- **D63. Share retained surface sessions and pane plumbing (Mark, 2026-12-20).**

  Outcome: applies D44. Use Cambium’s `RunnerSurfaceSession` for Personae, Redshank notes, answers, resident and invited graphs, and the mod viewer. Preserve equal-size refreshes, dynamic leaves, focus, record actions and responses. Graphshell W1 owns the reusable pane shell. An inline mount must keep its actual host’s DOM and focus.

  Links: area panes · draws on graphshell-synthesis D44 · plans graphshell-synthesis P2, graphshell-synthesis P12 · summary Reuse Cambium sessions and Graphshell pane composition

- **D64. Scope JSON-LD script selection to data navigation (Mark, 2026-12-20).**

  Outcome: new. Use a fragment to select the named script when explicitly opening an HTML document as data. Report an absent or invalid target. Keep capture, identity, verification and signature processing on the whole document.

  Links: area stack · plans graphshell-synthesis P10 · summary Scope fragment selection to explicit linked data navigation

### Browsing layers, 2026-12-20

Mark: “Agreed, aaaa” to the four [simulation layer choices](2026-12-20_simulation_layers_design.md). These refine D61. The model is settled; the storage and execution details in the design still need implementation checks.

- **D65. A body belongs to an occurrence (Mark, 2026-12-20).**

  Outcome: refines D61. Give each occurrence in each layer its own position, pin and motion. They point to the same underlying page. Moving one occurrence must not duplicate a resource, open another page or move the other occurrence.

  Links: area stack · draws on graphshell-synthesis D61 · plans graphshell-synthesis P4 · summary Give each appearance an independent body and keep the page identity

- **D66. A layer can follow a saved query (Mark, 2026-12-20).**

  Outcome: refines D52 and D61. Keep explicit inclusions and exclusions alongside the reading. Evaluate the admitted reading once and preserve its occurrence identities. Distinguish manual edits from query matches in Arrange. The membership rules live in the Mere.

  Links: area roster · draws on graphshell-synthesis D52, graphshell-synthesis D61 · plans graphshell-synthesis P4 · summary Combine saved readings and per-layer membership edits

- **D67. Choose effects per layer pair (Mark, 2026-12-20).**

  Outcome: refines D61. Select contact, link and field effects independently for each pair. Permit one-way influences: a Forme can push nonmembers away without their pushing its cells back. Isolation covers all forces, not only collisions. Neither paint order nor the number of mask bits limits the number of layers.

  Links: area stack · draws on graphshell-synthesis D61 · plans graphshell-synthesis P4, graphshell-synthesis P11 · summary Set interaction rules per layer pair and permit directed influences

- **D68. Share definitions and run motion locally (Mark, 2026-12-20).**

  Outcome: refines D61. Share permitted rules, starting positions and anchors. Each device solves its admitted inputs locally. Live coordinates can diverge. Reject stale worker frames when membership, inputs or permissions change. Shared rules do not grant access to the underlying data.

  Links: area stack · draws on graphshell-synthesis D41, graphshell-synthesis D61 · plans graphshell-synthesis P4, graphshell-synthesis P8 · summary Share authorized initial conditions and solve motion on each device

### Clip ownership, 2026-12-20

- **D69. Keep a selection independently of inserting it in a note (Mark, 2026-12-20).**

  Mark: “i think the clipping should be, perhaps, something both of them draw from something else. isn't that the point of fleece?” Answer: “Yes. Keep writes one retained clip and the graph points to it. Insert sends the same selection to Knot without also keeping it unless asked.”

  Outcome: new. Use a shared capture, not a mandatory authoring endpoint. Fleece supplies HTML extraction and anchors. An admitted document session supplies `DocumentClip`, including selectors, links and available artifacts. Use Gather and Eidetic for portable and retained clips. Keep clip stores one retained record; the graph points to it. Insert into note is a separate Knot action. Choosing both reuses the selection. Neither choice implies permission to export private backing. The choice of how to distribute the editor is separate.

  Links: area stack · plans graphshell-synthesis P8, graphshell-synthesis P10 · summary Keep document selections as retained clips independently of optional note insertion

### Workbench behavior, 2026-12-21

- **D70. Opening focuses; Duplicate view creates another showing (Mark, 2026-12-21).**

  Mark: “Focus the existing view in this workbench. Offer Duplicate view for a second position, history and scroll state.”

  Outcome: refines D9. Resolve within the current workbench by the bound document identity, never by a title or URL. An explicit duplicate gets a new view identity, placement, navigation history and reading position. It still references the same underlying member. Closing one does not close another. Reopen preserves each showing.

  Links: area panes · draws on graphshell-synthesis D9 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Focus an existing showing unless Duplicate view is requested

- **D71. Tear out to another browser window when available (Mark, 2026-12-21).**

  Mark: “Use a second browser window when allowed, forwarding actions to the original tab. Fall back to floating in-page.”

  Outcome: new. The original tab retains the writer lease. A window presents the transferred view and forwards actions to its owner, not a second project launch. Do not relinquish the source before the receiver confirms the handoff. A blocked window falls back to an in-page float, preserving identity and pending edits. Reject stale senders, stale ownership and replayed actions. Transferring a view is not a navigation.

  Links: area panes · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Detach web views with one writer and an in-page fallback

- **D72. Project a constrained split as a focused pane and switcher (Mark, 2026-12-21).**

  Mark: “Show the focused pane with a switcher whenever the panes can't fit. Restore the splits unchanged when space returns.”

  Outcome: new. Project the current pane and a way to reach its peers. Retain split proportions, identities, inactive tabs and reading state. Do not persist the constrained projection as a change to the split. Recompute after resizing, zoom or changes to available space. Use the same projection for input, painting and accessibility.

  Links: area panes · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Show one pane without changing saved splits when space runs out

- **D73. Share the Forme limits as defaults (Mark, 2026-12-21).**

  Mark, on configurable limits versus keeping the current limits: “2 as 1's default, leading to 1 if the web can support config”.

  Outcome: refines D44. Use the existing Platen limits of 256 members, 1,024 remembered tile IDs and 32 levels as the common defaults. Make them configurable when supported by the web host. Check saved layouts as well as edits, report the limit reached and preserve recoverable work. Do not reuse a retired identity while a saved reference, undo record or pending action can still name it.

  Links: area panes · draws on graphshell-synthesis D44 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Keep Platen limits as defaults and allow supported configuration

- **D74. Personal layout changes save immediately (Mark, 2026-12-21).**

  Mark: “Save personal splits, tabs and floats immediately. Keep explicit edits and undo for named or shared arrangements.”

  Outcome: new. Personal placement goes to the current session save. Editing a named or shared arrangement is a separate transaction with Apply, Discard and undo. A local projection, resize or focus change cannot publish changes to the arrangement. Keep pending edits recoverable on failure.

  Links: area panes · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Save personal placements immediately and edit named or shared arrangements explicitly

- **D75. Detached views return or take over under the writer lock (Mark, 2026-12-21).**

  Mark: “Return the pane on close, but allow the detached window to take over after acquiring the writer lock and reconciling saved state.”

  Outcome: refines D71. Closing the child returns the same view to the original workbench. Loss of contact alone does not make a writer. Reacquire the profile lock, check the session and saved revision, reconcile pending actions against acknowledged writes and preserve unresolved edits before resuming writes. Only one contender can take over. Old messages must not replay against a new owner.

  Links: area panes · draws on graphshell-synthesis D71 · plans graphshell-synthesis P8, graphshell-synthesis P9 · summary Return a detached pane on close and require exclusive custody and reconciliation for takeover

- **D76. Measure fit against overridable pane minimums (Mark, 2026-12-21).**

  Mark: “Use minimum readable sizes declared by each pane, measured after rails, zoom and any docked drawer. Let people override them.”

  Outcome: refines D72. Resolve the active pane's declared minimum width and height in each stack with personal overrides. Measure each split allocation after divider space in logical pixels. Compare it with those minimums after accounting once for zoom, visible rails and the docked drawer. An overlay is not a docked drawer. Restore the same split as soon as it fits.

  Links: area panes · draws on graphshell-synthesis D72 · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Project constrained layouts using declared pane minimums and personal overrides

### Workbench refinements, 2026-12-21

Mark: “Yep, A on all seven. Go ahead and extend Cambium, too.” The selected alternatives below are in answer order.

- **D77. Resolve repeated opens within the workbench (Mark, 2026-12-21).**

  Selected: “Current showing, otherwise layout order”.

  Outcome: refines D70. When the current showing references the requested document, keep it. Otherwise choose the first showing of that document in layout order. A direct tab or rail selection names an exact showing.

  Links: area panes · draws on graphshell-synthesis D70 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Resolve repeated opens within the workbench

- **D78. Place a duplicate next to its source (Mark, 2026-12-21).**

  Selected: “Adjacent tab”.

  Outcome: refines D70. Insert immediately after the selected showing in its own stack and focus the new showing. Do not split the stack or add a graph member.

  Links: area panes · draws on graphshell-synthesis D70 · plans graphshell-synthesis P7 · summary Place a duplicate next to its source

- **D79. The open limit counts showings (Mark, 2026-12-21).**

  Selected: “Count showings”.

  Outcome: refines D73. Count each open showing, even if another showing has the same document. Enforce the same limit on edit, save and restore. Keep the existing forme.members key for compatibility.

  Links: area panes · draws on graphshell-synthesis D73 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary The open limit counts showings

- **D80. Include the drawer in constrained switching (Mark, 2026-12-21).**

  Selected: “Join the switcher”.

  Outcome: refines D72. When the stage does not fit, include the utility drawer tabs in the same focused presentation. Keep the ordinary dock or overlay behavior when the stage fits. Recompute without writing a replacement split.

  Links: area panes · draws on graphshell-synthesis D72 · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Include the drawer in constrained switching

- **D81. Present a detached pane in its own Cambium viewport (Mark, 2026-12-21).**

  Selected: “Extend Cambium with a second viewport”.

  Outcome: refines D71. Give the child its own presentation extent and input coordinates while retaining one application runner and writer. Do not enlarge the primary canvas and extract a second rectangle. D75 still governs handoff, return and takeover.

  Links: area panes · draws on graphshell-synthesis D71 · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Present a detached pane in its own Cambium viewport

- **D82. Duplicate the current passage and navigation history (Mark, 2026-12-21).**

  Selected: “Copy passage, appearance and history, then diverge”.

  Outcome: refines D70. Copy the current reading anchor and appearance, the navigation trail on both sides of its cursor and the cursor itself. Rebind the current entry to the new showing without recording a visit. Moving, scrolling and revisiting one showing must not move its peer.

  Links: area panes · draws on graphshell-synthesis D70 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Duplicate the current passage and navigation history

- **D83. Keep personal minimums outside the authored project (Mark, 2026-12-21).**

  Selected: “Project defaults plus personal overrides”.

  Outcome: refines D76. Resolve the pane declaration, then the authored minimum, then the saved personal override. Clearing the personal override reveals the current project default. A local preference is not an edit of a named arrangement or the project.

  Links: area panes · draws on graphshell-synthesis D76 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Keep personal minimums outside the authored project

### Personal workspaces and navigation, 2026-12-21

Mark: “aaab (the compass eats the back and forward role, no need to duplicate)”.

- **D84. Remember personal pane minimums per project and workspace (Mark, 2026-12-21).**

  Selected: A. Persist across local profile sessions.

  Outcome: refines D83. Key the saved sizes by the project and its workspace within the local profile. Reset reveals the current authored default. Refuse an unreadable record rather than overwriting it.

  Links: area panes · draws on graphshell-synthesis D83 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Remember pane minimums for each local project workspace

- **D85. Name the complete arrangement (Mark, 2026-12-21).**

  Selected: A. Include outer panes and inner reading tiles, excluding private history and preferences.

  Outcome: refines D74. Capture both levels together. Applying a named change is explicit, undoable and separate from using the arrangement. Keep a failed edit recoverable. Capture placement rather than a narrow-screen projection, preferences, history or reading anchors.

  Links: area panes · draws on graphshell-synthesis D74 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Name both layout levels without personal settings or history

- **D86. Give visible duplicates independent live sessions (Mark, 2026-12-21).**

  Selected: A. Load the page anew.

  Outcome: refines D70. A second showing of a live document has its own engine session when visible. Route frames, actions and retirement by showing. Reload the address rather than implying that the engine copies running scripts or unsent form input.

  Links: area panes · draws on graphshell-synthesis D70 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Isolate live sessions by showing while retaining document identity

- **D87. Let the compass navigate the focused reader (Mark, 2026-12-21).**

  Selected: B. “the compass eats the back and forward role, no need to duplicate”.

  Outcome: refines D82. The compass owns Back and Forward for the focused showing. Resolve availability, hint and action against the same destination. Keep Up and Down for scope changes. Do not add a second pair of reader buttons.

  Links: area chrome · draws on graphshell-synthesis D82 · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Route compass history through the focused reader

- **D88. Double the arrow to leave the current history (Mark, 2026-12-21).**

  Mark: “This is already settled; right now the arrow back doubles when it crosses out of the scope. So 1 de facto”.

  Outcome: applies D87. A single arrow navigates a live page or a retained reader within scope. At its boundary use the existing doubled arrow and trail destination hint. If the same transition appears in both histories, consume it once. A page traversal in flight cannot fall through to the wider trail.

  Links: area chrome · draws on graphshell-synthesis D87 · plans graphshell-synthesis P7, graphshell-synthesis P9 · summary Preserve the doubled arrow for crossing scope history

- **D89. Navigation belongs to a showing (Mark, 2026-12-21).**

  Mark: “This sounds like fili/stemma/node lineage should be applied to views. 1 i guess”.

  Outcome: refines D86. When two live views start at A and one follows a link to B, keep A intact. Reuse or create the graph member for B and follow it in the navigating view. Use Stemma lineage with a cursor for that view. Back returns it to A without moving its peer. The identity Platen assigned at duplication remains stable.

  Links: area panes · draws on graphshell-synthesis D86 · plans graphshell-synthesis P7, graphshell-synthesis P8 · summary Navigate each live view along its own graph lineage

- **D90. Reopen the exact graph arrangement (Mark, 2026-12-21).**

  Mark: “Restore the exact tools and documents in that graph, including duplicate views.”

  Outcome: refines D85. Keep the graph, application and workspace binding with the catalog. Restore the named panes, open reading views, their document bindings and their placement. Never substitute whatever the reader happens to have open.

  Links: area panes · draws on graphshell-synthesis D85 · plans graphshell-synthesis P7 · summary Reopen the same graph tools and reading views

- **D91. Refuse an incomplete named layout (Mark, 2026-12-21).**

  Mark: “Leave the current workspace untouched and identify what’s missing. Keep the saved arrangement intact.”

  Outcome: refines D90. Validate both levels before changing either. Identify missing documents and roles before the ordinary personal loader can prune them.

  Links: area panes · draws on graphshell-synthesis D90 · plans graphshell-synthesis P7 · summary Refuse an incomplete arrangement without replacing the workspace

- **D92. Keep site sign-in separate from view identity (Mark, 2026-12-21).**

  Mark: “Share cookies and site storage with the original when the engine supports it. Keep navigation, media and input separate.”

  Outcome: refines D86. A new showing does not imply a new cookie jar. Host routing still distinguishes each live surface even when the two engines use the same profile directory.

  Links: area panes · draws on graphshell-synthesis D86 · plans graphshell-synthesis P8 · summary Share site storage where available and isolate view routing

- **D93. Mark the current page without selecting it (Mark, 2026-12-22).**

  Mark: “ok” to a separate current-page marker in Map and Roster, preserving selection and camera.

  Outcome: refines D89. The marker follows the document at the reader’s cursor. It is independent of the selected nodes and does not affect ordering, actions or camera position.

  Links: area panes · draws on graphshell-synthesis D89 · plans graphshell-synthesis P7 · summary Distinguish the current page from graph selection

- **D94. Keep the last active reader per graph (Mark, 2026-12-22).**

  Mark: “Keep marking the last active reader in that graph until it closes or another reader takes over.”

  Outcome: refines D93. Moving focus into Map, Roster or chrome leaves the marker on the open reader. Never substitute a selected node for a closed reader.

  Links: area panes · draws on graphshell-synthesis D93 · plans graphshell-synthesis P7 · summary Keep the active reader across focus changes

- **D95. Indicate a page beyond the edge of Map (Mark, 2026-12-22).**

  Mark: “Show an edge indicator toward an offscreen page. Hide it for filtered or folded nodes.”

  Outcome: refines D93. Use the node’s projected position in this Map. An out-of-scope or folded node has no indicator. Roster marks the current page when its own row is present.

  Links: area panes · draws on graphshell-synthesis D93 · plans graphshell-synthesis P7 · summary Point to offscreen pages within the current Map scope

- **D96. Switch to Map without revealing a page (Mark, 2026-12-22).**

  Mark: “Yes. Preserve selection and camera on the rail. Keep ‘Show page in Map’ as the explicit reveal.”

  Outcome: refines D93. The Map rail activates the pane without selecting a member, changing scope or fitting the graph. Fit changes the camera at the user’s request. Show page in Map can select the document and bring it into view.

  Links: area panes · draws on graphshell-synthesis D93 · plans graphshell-synthesis P7 · summary Separate switching to Map from revealing a document

- **D97. Highlight the bound Map selection in Roster (Mark, 2026-12-22).**

  Mark: “Highlight the Map selection in the bound graph. Use the diamond alone for the current page.”

  Outcome: refines D93. The binding chooses the graph. A followed Map supplies its own selection. Otherwise use the Map for that graph. Highlight all selected rows, including none when cleared. Reading a page supplies the diamond only.

  Links: area panes · draws on graphshell-synthesis D93 · plans graphshell-synthesis P7 · summary Keep the Roster highlight on the bound Map selection

Done when desktop and web agree on the document after duplicate, Back, Forward and close, moving focus does not clear it, and the indicator follows the viewport without changing the selection, camera or row order. Check offscreen, filtered and folded nodes separately. Switch to Map from the rail with a different page selected, then explicitly reveal the reader. Check empty and multiple selections in Roster.

Done when sizing survives a session change without crossing workspace boundaries, a named edit round-trips both levels without private state and survives a refused save, duplicate sessions do not retire or steer their peer, and the compass follows the focused history on each host. Check failure and restart paths as well as ordinary use.

### Rulings carried over from the synthesis branch, 2026-12-25

Mark made these between 2026-12-08 and 2026-12-14. They were recorded only on Turnstone's unmerged `synthesis-merge` branch, as D34 to D70, numbers this plan had meanwhile given to other rulings. Each entry names its branch key, which that branch's code comments and commits still use. None of this is on `main` yet unless an entry says so.

- **D98. Escape rejects an Ask only when the Ask has focus (Mark, 2026-12-08).**

  Mark was asked what Escape does to a pending trust or input prompt, where opening the Omnibar or pressing Escape anywhere rejected a pending Gemini certificate and closed its page (`cancel_smolweb_conversation`), and chose “Escape rejects, only when focused”. Escape with the Ask focused rejects the request. Escape elsewhere, `Ctrl+L` and `Ctrl+K` leave it pending. Closing the tile rejects it. Claude's readings, not ruled: an Ask blocks page input to its own tile only, and several Asks on one tile queue first in, first out with a count.

  Branch key: D35.

  Links: area chrome · plans graphshell-synthesis P2 · summary Escape rejects a focused Ask; the Omnibar and Escape elsewhere leave it pending; closing the tile rejects

- **D99. The history cutover runs now, with import, and access history syncs (Mark, 2026-12-08).**

  Mark was asked how the `AccessRecord` cutover (`H-A`) runs, where native Turnstone has no `AccessRecord` writer, recall and frecency read the `BrowsingTrace/v1` store, and access facets ride the session graph into personal sync and co-op, and chose “Do it now, access syncs”. Native Turnstone writes `AccessRecord`s on navigation, existing trace segments are imported one way, recall and frecency read access history, and access history syncs with the session graph like other facets. `BrowsingTrace/v1` stays readable for import only.

  Branch key: D37. Since 2026-12-24 a session's saved graph carries its visits between a person's own devices ([browsing domain](2026-12-23_browsing_domain_plan.md)). Build D99, D100 and D115 to fit that route, not beside it.

  Links: area trail · plans graphshell-synthesis P5 · summary AccessRecord is the live history writer, old traces import one way, and access history syncs

- **D100. Every visit is kept; a node's facet holds the visits to it (Mark, 2026-12-09).**

  Mark was asked where a visit lives when its page has no node of its own, since an `AccessRecord` is an access of a graph node and takes the node's current address while D13 and D27 leave a tile's earlier pages without a node, and chose “Every visit kept, nodes get theirs”. Every visit is saved as an `AccessRecord` with its real address in the session's history store, which is the authority recall and frecency read. A node's access facet holds the visits to that node and is the copy that syncs. This rules one `incipit-session` edit in Graphshell so a record keeps the visited address. Claude's readings, not ruled: recall lays access records out as events for Eidetic's existing mint rather than changing Eidetic; a synced-in facet record missing from the authority is copied in at session open.

  Branch key: D39.

  Links: area trail · amends graphshell-synthesis D99 · draws on graphshell-synthesis D13 · plans graphshell-synthesis P5 · summary every visit is an AccessRecord in the session's history store; a node's facet holds its own visits and syncs

- **D101. Co-op guests see visits without who or which device (Mark, 2026-12-09).**

  Mark was asked what co-op guests see of access history on shared nodes, where each record carries a required persona and device and host writers mark records `LocalOnly`, and chose “Visits, without who or which device”. Access history syncs whole to the person's own devices. A co-op guest receives visit times on shared nodes with persona and device left out.

  Branch key: D40.

  Links: area trail · amends graphshell-synthesis D99 · plans graphshell-synthesis P5 · summary own devices get whole access records; co-op guests get visits with persona and device removed

- **D102. The overlay drawer reopens from the bar, the palette and chords (Mark, 2026-12-09).**

  Mark was asked how the overlay drawer reopens with the Activity Rail off, and was offered a thin edge strip or a setting for one, and chose “Bar buttons, palette and chords”. With the Rail off the bar's `Inspect` and `Trail` buttons, the palette and `Ctrl+H` open the overlay; no strip is drawn.

  Branch key: D42. The `Trail` button is `Memory` since D55.

  Links: area panes · draws on graphshell-synthesis D117 · plans graphshell-synthesis P2 · summary no edge strip; the bar, palette and chords reopen the overlay drawer

- **D103. A visit's device id is the roster's, saved after the first unlock (Mark, 2026-12-10).**

  Mark was asked where an `AccessRecord`'s device id comes from, where the roster's device id is random and sealed in custody, Dramatis also derives a separate id from the machine name for SSH grants, and Turnstone held none, and chose “Roster device id, saved after unlock”. Turnstone reads the roster's device id once custody is unlocked and keeps the plain id in its profile, so later visits carry it while custody is locked. Visits written before a device is enrolled carry a placeholder.

  Branch key: D43.

  Links: area trail · draws on graphshell-synthesis D99 · plans graphshell-synthesis P5 · summary a visit's device is the roster's device id, kept in the profile after the first unlock

- **D104. Guests receive no visits until a guest view shows them (Mark, 2026-12-10).**

  Mark was asked what a co-op guest receives for each visit, where guests get a node's id, address and title today and no guest view displays visits, and chose “Nothing until a guest view shows it”. Co-op data is unchanged. D101 stands as the rule for what a guest may see, and is built with the first guest view that displays visits.

  Branch key: D44. Co-op only. Sync between a person's own devices is the browsing domain's.

  Links: area trail · amends graphshell-synthesis D101 · plans graphshell-synthesis P5 · summary co-op data carries no visits until a guest view displays them

- **D105. Visits held while locked are filed where they happened (Mark, 2026-12-10).**

  Mark was asked what happens to visits held while custody is locked when the session changes, and was offered dropping them or leaving them to be filed under whichever session is open at unlock, and chose “File them where they happened”. Each held visit remembers its session and is written to that session's history on unlock, even if another session is open by then.

  Branch key: D51.

  Links: area trail · draws on graphshell-synthesis D100 · plans graphshell-synthesis P5 · summary a held visit is written to the history of the session it happened in

- **D106. An Ask whose page has no open tile shows as a window Ask (Mark, 2026-12-12).**

  Mark was asked where an Ask shows when its page has no open tile (a Titan upload started from Map showed nothing), and was offered opening the page in a tile or a waiting mark in the bar, and chose “Window Ask under the bar”. A protocol input for a node with no tile shows in the band under the bar, as rename and Place do, and the layout stays as it is.

  Branch key: D52.

  Links: area chrome · draws on graphshell-synthesis D118 · draws on graphshell-synthesis D98 · plans graphshell-synthesis P2 · summary an Ask for a page with no open tile shows as a window Ask under the bar

- **D107. Arrange shows only the published controls while a pane publishes them (Mark, 2026-12-12).**

  Mark was asked which rows Arrange shows while a graph pane publishes controls, and was offered both with the published group first, and chose “Only the published controls”. While Arrange follows a pane that publishes controls, its own rows for Turnstone's graph are hidden.

  Branch key: D55. The controls here are the ones D49 has a surface offer.

  Links: area panes · draws on graphshell-synthesis D49 · plans graphshell-synthesis P3 · summary Arrange hides its own rows while it follows a pane that publishes controls

- **D108. A pane publishes a search and the Omnibar reads it (Mark, 2026-12-13).**

  Mark was asked how the Omnibar reaches a pane's kept-page search (D55), and was offered Turnstone reading the resident graph pane's state directly, and chose “Panes publish a search”. Cambium's surface contract gains a search beside records and controls: the pane answers a query with rows and takes the activation back, so any pane can offer one.

  Branch key: D56. Memory's Recall can read the same search (D55). D123 gives it an Omnibar lane.

  Links: area panes · draws on graphshell-synthesis D55 · draws on graphshell-synthesis D49 · plans graphshell-synthesis P3 · summary a pane publishes a search through Cambium's surface contract and the Omnibar reads it

- **D109. A kept-page hit opens a Read tile marked as a kept copy (Mark, 2026-12-13).**

  Mark was asked where a kept-page search hit opens, and was offered the graph pane as now or an Inspect section, and chose “Read tile, marked kept copy”. The kept text opens in a Read tile whose identity bar says it is a kept copy and not the live page.

  Branch key: D57.

  Links: area panes · draws on graphshell-synthesis D55 · draws on graphshell-synthesis D9 · plans graphshell-synthesis P3 · summary a kept-page hit opens the kept text in a Read tile marked as a kept copy

- **D110. Follow kept links is its own drawer tab (Mark, 2026-12-13).**

  Mark was asked where `Follow kept links` goes, and was offered a `Resource neighborhood` section or leaving it in the pane, and chose “Its own drawer tab”. The link-following view opens as a Utility Drawer tab, summoned from the palette.

  Branch key: D59.

  Links: area panes · draws on graphshell-synthesis D55 · draws on graphshell-synthesis D48 · plans graphshell-synthesis P3 · summary Follow kept links opens as its own Utility Drawer tab

- **D111. A kept copy tile reads its text again from the resident (Mark, 2026-12-13).**

  Mark was asked how a kept copy reopens after a restart, where its text was held for the session only, and was offered leaving the one-line notice or saving the text with the session, and chose “Read it again from the resident”. The tile remembers its graph, page and version, and asks the resident for the text when it reopens. It says so when the resident cannot be reached.

  Branch key: D61.

  Links: area panes · draws on graphshell-synthesis D109 · draws on graphshell-synthesis D108 · plans graphshell-synthesis P3 · summary a kept copy tile remembers its graph, page and version and reads its text again from the resident

- **D112. A background tab's permission or sign-in Ask waits on its tab with a mark (Mark, 2026-12-13).**

  Mark was asked where a permission or sign-in request from a background tab shows, since it was not drawn and could still take typing, and was offered showing it under the bar right away or bringing the asking tab forward, and chose “On its tab, with a waiting mark”. The Ask waits on its tile and shows when that tab comes forward. The tab gets a mark, and a hidden Ask never takes the keys.

  Branch key: D64.

  Links: area chrome · draws on graphshell-synthesis D118 · draws on graphshell-synthesis D106 · plans graphshell-synthesis P2 · summary a background tab's permission or sign-in Ask waits on its tab with a mark and never takes the keys while hidden

- **D113. Kept pages are seen headed through the co-op run on the iMac (Mark, 2026-12-13).**

  Mark was asked where kept pages get seen in a real window, since the resident graph needs a running Djinn and the Windows machine the branch is built on has no harness that starts one, and was offered a Windows harness for Djinn, a stand-in resident inside the test build, or leaving it unit-tested, and chose “Co-op run on the iMac”. The co-op baseline (`support/graphshell-coop`) is extended to search kept pages, open a kept copy and follow kept links, and runs on iMac-M4. Turnstone windows open on that Mac's screen while it runs.

  Branch key: D65.

  Links: area testing · draws on graphshell-synthesis D109 · draws on graphshell-synthesis D111 · plans graphshell-synthesis P3 · summary kept pages, the kept copy and kept links are seen headed by an extended co-op baseline run on the iMac

- **D114. Labelling every node when few are in view is its own switch (Mark, 2026-12-13).**

  Mark was asked what labels Map nodes when few are in view, where the branch made every node a caption candidate at or under the label budget and the attention grammar picked above it, and was offered keeping one setting for both jobs or letting the grammar always pick, and chose “Its own switch”. Label every node when few are in view is a Settings switch, on by default. The budget row (default 40) only caps how many captions show at once.

  Branch key: D66.

  Links: area panes · plans graphshell-synthesis P5 · summary a Settings switch, on by default, labels every Map node when few are in view, and the label budget only caps captions shown

- **D115. A held visit is copied to its node's facet when the session next opens (Mark, 2026-12-13).**

  Mark was asked whether a visit filed at unlock into a session that is not open ever reaches its node's facet, which only an open session writes and which is the copy that syncs, and was offered leaving the facet to visits made while open, and chose “Copy it at next session open”. When the session next opens, visits in its history store that the node facets lack are copied in, so a held visit syncs to other devices.

  Branch key: D67.

  Links: area trail · draws on graphshell-synthesis D105 · draws on graphshell-synthesis D100 · plans graphshell-synthesis P3 · summary at session open, visits in the history store that node facets lack are copied into the facets

- **D116. The co-op run waits for the merge (Mark, 2026-12-14).**

  Mark was asked how the iMac co-op run gets past the harness's freeze checks, where `freeze.py` requires Graphshell's HEAD to equal the commit Turnstone's lock pins, allows no patched path suppliers and runs cargo itself, and was offered a look-only runner beside the harness or a branch mode in `freeze.py`, and chose “Wait for the merge”. The extended co-op baseline of D113 runs once the branches are on `main` at pinned commits, through the harness as it is. Until then kept pages, the kept copy and kept links stay unit-tested and unseen in a window.

  Branch key: D70. The branch is being ported in pieces rather than merged, so the run follows the kept-page port.

  Links: area testing · amends graphshell-synthesis D113 · plans graphshell-synthesis P3 · summary the extended co-op baseline runs after the merge at pinned commits; no runner or branch mode is built for the branch

Mark, 2026-12-25, on seven branch rulings it was unclear whether later ones had replaced, shown a recommended answer for each: “yes”. That settles D117–D123.

- **D117. Drawer width is a setting that can also be dragged (Mark, 2026-12-25).**

  Outcome: The drawer's width and the Stage floor stay settings, and dragging the docked divider sets the width. D46's 320 and 580 are their defaults. Settles branch D34, D41.

  Links: area panes · amends graphshell-synthesis D46 · plans graphshell-synthesis P2 · summary the drawer width and Stage floor are settings, a drag sets the width, and D46 gives the defaults

- **D118. Rename and Place prompts attach to whatever asked (Mark, 2026-12-25).**

  Outcome: Applies D48: the prompts attach to the requester, not to a band under the bar. Asks with no open tile still use that band (D106). Settles branch D36.

  Links: area chrome · draws on graphshell-synthesis D48 · plans graphshell-synthesis P2 · summary rename and Place prompts attach to the requester

- **D119. An attached prompt is called an Ask (Mark, 2026-12-25).**

  Outcome: Use *Ask* in code, labels and docs for the prompts D48 calls sheets. “Sheet” already names the Cambium stylesheet and `SheetLeaf`. Settles branch D38.

  Links: area chrome · amends graphshell-synthesis D48 · plans graphshell-synthesis P2 · summary a prompt attached to a tile, pane or window is called an Ask

- **D120. Overview opens in the drawer, one per space (Mark, 2026-12-25).**

  Outcome: Overview is a Utility Drawer tab beside Memory, with a setting to open it on the Stage instead. A space holds one; `Show downloads` focuses it and reveals that section. `Ctrl+H` stays with Memory (D55). Settles branch D53, D63.

  Links: area panes · amends graphshell-synthesis D3 · draws on graphshell-synthesis D15 · draws on graphshell-synthesis D55 · plans graphshell-synthesis P2 · summary Overview is a drawer tab beside Memory, one per space, with a setting for the Stage

- **D121. The Drawer button folds with the other commands (Mark, 2026-12-25).**

  Outcome: Applies D34: on a narrow bar the Drawer button goes into the labelled overflow like any other command. No width reserves a place for it. Settles branch D54, D62.

  Links: area chrome · draws on graphshell-synthesis D34 · draws on graphshell-synthesis D102 · plans graphshell-synthesis P2 · summary the Drawer button folds into overflow on a narrow bar

- **D122. Page-keeping controls live in Memory (Mark, 2026-12-25).**

  Outcome: The keeping switch, `Refresh` and `Keep this page's text` go in Memory, which already owns retention (D55), not in Arrange. Settles branch D58.

  Links: area panes · draws on graphshell-synthesis D55 · plans graphshell-synthesis P3 · summary the keeping switch, Refresh and Keep this page's text are in Memory

- **D123. Kept-page search is a fifth Omnibar lane (Mark, 2026-12-25).**

  Outcome: `Search kept pages` opens a lane holding only that pane's hits. It joins the four D48 keeps. Settles branch D60.

  Links: area chrome · amends graphshell-synthesis D48 · draws on graphshell-synthesis D108 · plans graphshell-synthesis P3 · summary kept-page search is its own Omnibar lane, the fifth

The other branch rulings are not carried over. Later rulings replaced three: retiring Trail (branch D47, now D55), Places as a drawer tab (branch D48, now D47) and the rail on for every layout (branch D68, now D45). This plan already held D45, D46 and D49 of the branch as D48 and D49, and its D69 as D34. Its D50, paper and ink, landed through Cambium's paper plan.

- **D124. The rail switches the base pane (Mark, 2026-12-29).**

  Mark: “that rail should define the main activity you're doing. And that pane is the main pane. It's like the base pane.”

  Accepted: “the base pane stays the base pane even when you have splits open. Clicking the rail doesn't replace whichever pane happened to have focus last.” “You open Turnstone into one activity, and the workspace becomes more elaborate only when you deliberately arrange it that way.”

  Outcome: refines D3 and replaces D47’s automatic split on the rail. Switch the base to Map, Read, Roster, Overmap, Inspect, Arrange, Memory, Places or Settings as admitted by the application. Remember each view. Search, Fit and Tabs are commands. Right-click offers Open beside and Open in new window. Drag places the activity. D45–46, D72, D74, D93–97 and D117 still apply. Other routes can still summon tools in the drawer or beside a pane.

  Links: area panes · amends graphshell-synthesis D3 · amends graphshell-synthesis D47 · draws on graphshell-synthesis D96 · plans graphshell-synthesis P2 · summary the rail switches a persistent base stack and explicit placement opens additional views

- **D125. A named arrangement chooses its opening activity separately (Mark, 2026-12-29).**

  Mark: “Yeah, keep Read and show B and C if you're just opening the arrangement” and “The documents belong to the arrangement. Let's go with your recommendations and implement it.”

  Outcome: refines D85, D90 and D124. Each named arrangement has **Opens on**: Current activity by default for new arrangements, or an admitted activity. The current activity is the base, not the focused peer. Capture does not change this choice. Older arrangements keep the activity they were saved on. Opening restores the arrangement's documents and placements, even when keeping Read. It does not substitute the previously open document.

  If only the preferred opening activity is unavailable, explain and keep the current activity without rewriting the preference. D91 still refuses a missing required pane or document. Followers use the retained activity’s source, keeping a valid prior source for a retained follower. Explicit bindings and pins take precedence. This changes named Open, not personal session resume.

  Links: area panes · amends graphshell-synthesis D85 · amends graphshell-synthesis D90 · amends graphshell-synthesis D124 · draws on graphshell-synthesis D91 · plans graphshell-synthesis P7 · summary named layouts choose a base activity separately from their documents and panes

- **D126. Compact reading tabs (Mark, 2026-12-29).**

  Mark: “Yeah, let's go with 24 and 180.”

  Outcome: refines D9. Reading tabs are 24 logical pixels high and at most 180 wide. Keep short titles compact, make room for the close control and retain the full title as the accessible name. This sizes the handles inside Read, not the surrounding pane or Roster headers.

  Links: area chrome · amends graphshell-synthesis D9 · draws on graphshell-synthesis D72 · plans graphshell-synthesis P7 · summary reading tabs use a 24 pixel row and a 180 pixel width cap

- **D127. Opening an arrangement adds one compass step (Mark, 2026-12-30).**

  Mark: “Opening an arrangement should count as a navigation step. Back takes you to A, Forward restores B and C.” When B has a previous page X: “A first, with the doubled arrow. Keep X in B’s history and let the user choose it directly.”

  Outcome: refines D88 and D125. After opening B and C from A, the doubled Back arrow returns to the previous workspace ahead of the incoming tab’s older pages. Forward restores the split that opened. A subsequent page navigation steps within the showing first. Let the user choose the tab’s own previous or next page directly. Keep its lineage and position separate from its peers. A is not inserted into B or C. Pending traversal still blocks fallthrough. Validate both levels before moving the cursor. Activity switches and personal resume do not open a named arrangement.

  Links: area chrome · amends graphshell-synthesis D88 · amends graphshell-synthesis D125 · draws on graphshell-synthesis D89 · draws on graphshell-synthesis D91 · plans graphshell-synthesis P7 · summary Named Open adds one compass step and leaves tab histories available

- **D128. Choose a page or arrangement from Back (Mark, 2026-12-30).**

  Mark: “Can we make it so right-clicking or long pressing Back shows the tab’s history, with the arrangement steps in there too, distinguished by the doubled arrow?”

  Outcome: refines D127 and applies D87–D89. Open one menu from Back by secondary click or hold. Put the ordinary Back destination first. A single arrow names a page of this showing. Double the arrow and name the wider destination for an arrangement crossing. Choosing a page does not rewind its peers. Choosing a layout reuses the saved crossing rather than opening its catalog entry again. The menu is a view onto existing visits, not another history. Release after opening it must not navigate.

  Links: area chrome · amends graphshell-synthesis D127 · draws on graphshell-synthesis D87 · draws on graphshell-synthesis D88 · draws on graphshell-synthesis D89 · plans graphshell-synthesis P7 · summary Choose tab pages and layout crossings from the Back menu

- **D129. Mirror the Back menu on Forward (Mark, 2026-12-30).**

  Mark: “Can we do the same thing for Forward?”

  Outcome: applies D128 in the other direction. Right-click or hold Forward to choose later pages of this showing and arrangements on the current Forward path. Use › for pages and » for crossings, with the ordinary Forward destination first. Restore the chosen crossing's saved placement, even if its catalog entry has changed. A new branch replaces the abandoned Forward choices. The same keyboard, cancellation and pending-navigation rules apply in both directions.

  Links: area chrome · draws on graphshell-synthesis D128 · draws on graphshell-synthesis D127 · plans graphshell-synthesis P7 · summary Mirror the history menu on Forward

### Forme on Map, 2026-12-31

- **D130. Expand a Forme into a working layout (Mark, 2026-12-31).**

  Mark: “Keep a compact footprint on Map, with an expandable layout showing each tile and stack. Allow a tile to become a working view in place. (Recommended)”

  Outcome: refines D65, D70, D74 and D124. Map and Read can present the
  same arrangement at different scales. A person can use a chosen tile
  on Map without visiting a second copy of the page. Expansion, working
  in a tile and editing the layout are distinct operations.

  Links: area panes · draws on graphshell-synthesis D65, graphshell-synthesis D70, graphshell-synthesis D74, graphshell-synthesis D124 · plans graphshell-synthesis P5a · summary Expand a compact Forme on Map to arrange and use the same tiles and stacks as Read.

### Temporary layers, 2026-12-31

- **D131. Keep a live arrangement or freeze one sample (Mark, 2026-12-31).**

  Mark: “Keep the live arrangement and its source rules, with a separate option to freeze the current members and positions. (Recommended)”

  Outcome: refines D65, D66 and D68. Keep preserves the live mapping
  after the overlap ends. Freeze captures the permitted membership and
  positions at one accepted sample. Both are explicit edits.

  Links: area panes · draws on graphshell-synthesis D65, graphshell-synthesis D66, graphshell-synthesis D68 · plans graphshell-synthesis P5c · summary Keep live layer rules or explicitly freeze the current members and positions.

- **D132. Navigate layers around a selected page (Mark, 2026-12-31).**

  Mark: “Keep the selected page in place on screen when it exists in both layers. Otherwise keep the current camera. (Recommended)”

  Outcome: refines D65 and D130. Change the local camera to hold the
  matched page at its screen point. Otherwise leave the camera alone.
  Layer inspection does not add a navigation step.

  Links: area panes · draws on graphshell-synthesis D65, graphshell-synthesis D127, graphshell-synthesis D130 · plans graphshell-synthesis P5c · summary Anchor layer changes on the selected page or preserve the current camera.

### History page, 2026-12-30

- **D133. Ctrl+T opens the history page across all sessions, with a switch for the current one (Mark, 2026-12-30).**

  Asked whether `Ctrl+T` opens the history page and whether it spans sessions ("I'd show all, with a switch."), Mark answered on 2026-12-30: "Your picks are fine".

  Outcome: amends D12. `Ctrl+T` opens the history page instead of the Omnibar alone, and shows all sessions of the active persona with a switch to narrow it to the current session.

  Links: area chrome · amends graphshell-synthesis D12 · draws on graphshell-synthesis D13 · draws on graphshell-synthesis D22 · plans graphshell-synthesis P2 · summary Ctrl+T opens the history page across all sessions with a switch for the current session

### Responsive navigation, 2026-12-13

Done when the primary controls fit one row at 320 and 420 logical pixels, including reserved native space, the displaced commands remain reachable, and resizing an active address edit keeps its buffer and selection. The collapsed control opens the same editor; its warning describes the current page, not the text being typed.

**Future direction, not implemented customization.** Mark expects reordering and docking “at any of the edges” later. The “gold star” is being able to put any command there. Store order by stable command ID, apart from edge and transient overflow. Resolve targets and availability against current context at invocation. A command's changing title, destination or translated label cannot serve as its persistent ID. Keep native controls, drag regions and trust indication outside the customizable command set.

**Reading, not ruled:** browse the same catalog by subject (page, map, tile, media) and filter by operation. Search, shortcuts, palette, context menu and buttons project that catalog; contextual ranking is not a taxonomy. A side dock would use the available length and open the editor inward. Current toolbar placement remains top or bottom.

## What converges where

The [native App](../src/app/mod.rs) already does two jobs: it runs a
workspace and it acts as a browser. The imported [GraphshellApp](../ports/graphshell/src/app.rs)
and [TreePage](../ports/graphshell/src/web_tree.rs) mix the same jobs in
a different way. Retiring the imported controller alone would leave the
general workspace trapped in the browser.

**Two destinations, one startup path.** Graphshell supplies the modular
workspace and the runner for authored applications. Turnstone supplies
the reference application project, browser operations and its branded
distribution. The same runner opens the same definition in an equivalent
general host. The browser is a client of the stack's public capabilities
rather than a second implementation of them.

The shared contract and W0–W8 acceptance targets are specified in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-19_pane_workspace_plan.md`.
This plan owns browser adoption. The work numbers pair responsibilities,
not release order. Existing receipts stay with the behavior and build
they actually exercised.

| Product work | Graphshell supplies | What Turnstone must still show |
| --- | --- | --- |
| P0, P7 · W0–W3, W7 | Application resolution and startup, pane bindings, arrangements and view lifetimes | Branded and general hosts use the same project revision and runner. The same browser providers enforce typed effects and late-result checks. |
| P1–P2 · W1–W3, W5 | Placement requests, tool contributions, contextual commands, readings and navigation | Stage, drawer, rails, title bar, Compass, Omnibar, prompts, browser chords, appearance, focus and accessibility meet the product specification below. |
| P3–P4 · W2–W5 | Standard data views, producer binding, inspections and routing to the owner | Local, resident and invited work is navigable together. Refusals, missing capabilities and stale targets stay visible. Map, Read and Roster can keep different views of one source. |
| P5, P10 · W3–W5, W7 | Guest mounting, block previews, projection controls and workflow dispatch | Keep, Memory, source evidence, research, inline Knot edits, Places, sharing and browser permissions have one product path each. |
| P6, P8–P9 · W6–W8 | Application revision handling, validated portable workspace data and rebinding | Restore real desktop and edited web sessions, preserve Companion and the viewer, and retire the second editable app only at parity. |
| P11–P12 · W0–W8 | Project editing, packaging, library correctness and dependency checks | Measure the shipped compositions. Catch duplicate workspace owners as well as duplicate browser behavior. Check the full D39 matrix. |

## Turnstone as an authored application

**What ships.** Maintain the stock application project with Turnstone,
as reviewable definitions and assets. Ship its validated revision together
with the hosts and compatible providers. A person should be able to
open that exact project in Graphshell and see how the browser they are
using was put together. Its definition is the source of the product's
composition, not an export reconstructed from Rust after startup.

| Owner | What lives there |
| --- | --- |
| Turnstone application project | Identity and entries, required and optional roles, initial spaces, source slots, view recipes, tiers, command bindings, workflows, secondary chrome, defaults and presentation assets. Define how a fresh session, an address, a saved workspace or an invitation enters the product. |
| Browser providers in `turnstone` and the other operation owners | Resolve addresses, enforce user-agent and origin policy, navigate, report completed visits, handle engine and protocol callbacks, keep or retrieve content, perform authorized edits and report typed outcomes. |
| Packs, mods and attached producers | Declare and supply contributions through the stack contracts. A compiled-in browser service may fill a role. A remote projection may fill another. A role need not correspond to a new mod or crate. |
| Branded host | Bind the platform, supply the stock definition and providers, protect primary navigation, real location and trust indicators, consent, window controls and reset. Use the shared runner even when everything ships in one binary. |

**Which choices become authored?** The existing P1–P5 UI specification
is the required behavior of the stock project plus the protected host
surfaces. It is not a list of controls to hardwire into every host.

| Existing decision | Author in the project | Keep with the operation owner |
| --- | --- | --- |
| D30, D34, D45–D48 · navigation and tools | Offer Keep on the indicated link, bind commands and target rules, place tools and choose the initial rail and drawer behavior. | Resolve the actual link and target, enforce D30's keep-without-opening behavior and preserve the host-owned D34 row and permission prompts. |
| D49, D55 · Arrange and Memory | Bind Arrange to the layout owner. Organize Memory's lifecycle readings and commands, including Recall, using the existing saved pane identity. | The source determines what can be read or changed. Validate the target, retention and access; report a completed operation or its refusal. |
| D52, D56 · linked readings | Connect the query result to Map and Roster by derivation; offer detaching a copy. | Evaluate once within the admitted revision and scope. Return a typed reading reference, preserve occurrence identity and withdraw it on loss of access. |
| D42 · Knot and research | Bind source and destination choices, offer the inline block controls, and compose a capture or citation workflow. | The source verifies the exact version; Knot owns the editable buffer, revision, insertion, undo and save. |

A useful acceptance case is **Recall in Memory → open the selected kept
version → show its evidence**. The definition connects an admitted result
to a reading target and an evidence view. The selected source owner
returns the version and the reader confirms that it opened. Only then
can the final step target that showing. A queued request is not success.
If permission lapses, the version disappears or the pane is rebound,
keep the completed prefix visible and stop. Never substitute the live
URL for the requested version. The author can change the destination or
the response to failure without rewriting the retrieval implementation.

### Browser workflow results (P7, P12; proposed)

Make the workflow behind a control inspectable alongside the selected
application revision. The project chooses the connections. Turnstone
returns typed results through the reducer and the admitted provider.
The following are proposed port meanings, not new Rust APIs.

| Operation | Evidence needed to complete it | Insufficient evidence |
| --- | --- | --- |
| Select kept version | An admitted [saved source target](../src/saved_sources.rs) with its session, graph, node, manifest, text hash and optional selector | A [Recall hit](../src/action.rs) containing a URL, title and time |
| Open version | Reader confirms that target in a particular live showing. Correlate the request, pane occurrence and binding generation. | [Queuing the spawn](../src/app/saved_source_arms.rs) or a [node-only notification](../src/action/update.rs) |
| Show evidence | Evidence owner acknowledges binding to the confirmed showing and exact source | Whichever pane currently has focus |

Bind the Memory command to the chain above. Allow authors to change the
destination through a typed slot. Revalidate the captured target on use;
a second showing of the same source cannot satisfy the first request.
If evidence fails after opening, keep the reader and identify the failed
step. Retry only against the still-valid showing. A lost result after
dispatch requires reconciliation with the owner.

D69 supplies a second shape. **Keep** and **Insert into note** consume
the same admitted selection. One must not call the other to obtain it.
Expose Keep without a Knot destination. When both are requested, show
their outcomes separately. Retention returns the confirmed retained
reference; the graph points to it. Knot confirms its own
[insertion result](../src/knot_authoring/insert_clip.rs). A successful
Keep survives a stale note. Rebinding and retrying the note must not
retain or insert the same selection twice.

**Done when:** inspect the program and its actual invocation. Change a
destination in the definition alone. Open the same version twice, deliver
responses out of order, rebind a pane and lose permission between steps.
Show success only for the right showing. Exercise Keep alone, Insert alone
and both, including partial success. Check actual completions through D60;
a [deferred save](../src/app/command_invocation.rs) must still report
pending while its effect is queued.

### One browser project, several delivery targets

Preserve the split in [release hardening D2–D3](2026-12-10_release_hardening_plan.md).
The branded release can bring the application and compatible providers
together. That does not give the editable definition the ability to update
the browser, install engines or change the trusted location display.

| What changes | Responsible owner | Successful result |
| --- | --- | --- |
| Authored browser experience | Graphshell W7–W8 with Turnstone's project | A reviewed revision can be installed on compatible hosts without rebuilding either executable. |
| Native host, engine or provider binary | Existing package and platform owners | Base and optional engines obey their own target and release policies. Missing functionality is explained per entry. |
| Web application delivery | P9 web host | Definition, Wasm, glue, shell, workers and dependency declarations form one compatible offline set. A cached tab cannot mix two generations. |

**Done when:** deliver the same reviewed project to the branded and
general hosts, inspect it before boot, and compare provider resolution,
commands and actual outcomes with equivalent capabilities. Test a host
missing one optional tool, a missing required reader, a refused binding
and an interrupted upgrade. Preserve the installed revision and local
edits on failure. Change a workflow, install the new revision explicitly,
then restore the previous one without repeating a visit, a Keep or a note
insertion. Restoration switches definitions; it cannot undo those actions
or silently reverse a data migration.

## Native source disposition

A source directory is evidence of existing behavior, not the unit of a
move. Split the following responsibilities **inside** the native tree as
well as harvesting the imported one. Extend the existing toolkit owners
(D6). Keep the old app out of Graphshell's dependency graph.

| Native source today | Shared behavior to extract or adopt | Turnstone keeps |
| --- | --- | --- |
| [Pane registry](../src/panes/registry.rs), [blueprints](../src/panes/blueprint.rs), [bindings](../src/pane_binding.rs), [workspace stations](../src/app/workspace_stations.rs) | Registration, typed sources, context resolution, transfer, placement and restoration | Product catalog, saved kind compatibility, initial workspace, drawer choices, window integration and browser recovery |
| [Runtime pools](../src/app/runtime_pool.rs), `scene_state`, `graph_scenes`, `forme_context`, `workbench_pane`, `linked_queries` | View and arrangement scopes, source adapters, reusable query and projection bindings, including configurable tiers | Session adoption, data and recipe choices, browser selection links, saved preferences, which producer opens a member |
| [Shell services](../src/shell_services.rs), `scope_navigation`, `relationship_navigation`, `app/palette`, `observe`, `scenario` | Reading and command resolution, coordination and common observation targets | URL interpretation, search and shortcut policy, committed visits, browser history, product actions, scenarios and private transcript policy |
| [Contributed surfaces](../src/contributed_surface.rs), `resident_graph`, `graph_coop`, `remote_projection`, `mod_viewer`, `command_packs`, `behaviors` | Provider admission, mount lifetime, owner routing, extension registration and action checks | Turnstone endpoint disclosure, participant grants, installed providers, browser effects and revocation. Preserve Servitor's and the remote owner's authority. |
| `shell`, `surface`, `a11y`, `chrome_view`, `ui` | Use Cambium for placement primitives, controls, input and semantics. Bind the resulting surfaces to Graphshell contexts. | Native and browser integrations, active engines, the identity and trust indications people see, and application-specific input and accessibility tests |

Apply this to all 22 entries in `BUILTIN_PANES`, not just the imported
views. Offer Map, Workbench (labelled Read), Overview, Resource
neighborhood, Roster, Inspect and Arrange through the shared view kit.
Supply browser behavior to the Tile, Memory, Overmap, Settings and
Transcript surfaces. Alembic, Comms, Publishing, Shared document, Device
Receipts, Personae and Source block are product registrations or mounts
of their actual providers. Keep their workflows out of the general pane
registry. Runtime contributions use the same admission and lifetime rules.

Keep the portable [MCP route adapter](../crates/graphshell/graphshell-mcp/src/lib.rs)
in the shared-host review, independently of the GUI. It consumes
advertised intents over a carrier. Test it without mounting a workspace.
Turnstone keeps the launch and route policy it actually supplies. Keep
AI-facing access separate from radio management. The Pelt, Tabard and
Smolweb entry points, the [browser ontology](../crates/turnstone-ontology/src/lib.rs)
and native bootstrap remain product packaging and choices, not workspace
dependencies.

Treat the remaining three registrations, Resident graph, Invited graph
and Frozen Projection, as routes or presets for compatible views of a
source (Graphshell pane-workspace D3). Preserve launch affordances and
read old saved tags. Resolve the actual source and available readings
before choosing a presentation. A frozen card grants neither a writable
graph nor a live session. D32's retained MereView remains a valid
presenter. Preserve the [pane plan's](2026-11-02_pane_registry_and_graph_panes_plan.md)
native window, accessibility and input obligations.

## Deduplication matrix

| Aspect | Behavior and receiving owner | Harvested from the counterpart | Retired after parity |
| --- | --- | --- | --- |
| Workspace layout and tool stations | Graphshell pane custody over Cambium `workbench::Workspace`; Turnstone chooses Stage splits, lenses and tool defaults. Preserve the [native placement behavior](../src/pane.rs). | Bounded right Utility Drawer (`320px` docked or overlay; breakpoint in P2) and `.forme-drop-cue` split/stack drop previews from [ports/graphshell/src/web_tree.rs](../ports/graphshell/src/web_tree.rs). | Defaulting auxiliary panes (`Inspect`, `Memory`, `Gloss`, `Arrange`) to 50/50 stage splits; legacy conversions once real saves migrate. Preserve the shared descriptor model. |
| Top chrome, scope nav, and command dispatch | Graphshell context routing over Cambium and Hest. Turnstone contributes `ChromeSurfaces`, browser commands, the `>` lane and `ActivityRail` ([src/chrome_view/append_window_navigation.rs](../src/chrome_view/append_window_navigation.rs)). | Responsive popup/input clamping from `web_tree`; moving chrome-placement toggles out of primary menus into `Settings`. | `web_tree/{controls, navigation, location, scope_navigation}.rs`; non-navigation modal variants of `OmnibarMode`. |
| Prompts, trust gates, and protocol forms | Asks (D119) generalizing `DecisionCard` in [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs) per tile or pane. | Inline validation and stale-revision refusal clarity from `ports/graphshell` action forms and `chirograph` JSON-Schema forms. | `OmnibarMode::{SmolwebInput, SmolwebSubmission, MicronForm, SmolwebSubmissionResult, GeminiIdentity, GeminiTrust, Place, RenameSession}` hijacking the address bar. |
| Focus cards and selection previews | `cambium::focus_card_with_body` + [src/focus_card.rs](../src/focus_card.rs) + Scenograph context recipes. | Occurrence-scoped selection durability and multi-card paging cues from `web_tree/focus_card.rs`. | `ports/graphshell/src/web_tree/focus_card.rs`. |
| Reading surfaces and document tiling | Graphshell Workbench mounts + Turnstone `reading_view` + `pelt-core` multi-engine (`genet.livery`, `genet.reader`, `scry`, `weld`, `servo`, `smolweb`). | Visual drag-to-tile split/stack drop targets from `web_tree/forme.rs`; persistent Tile Identity Bar (`[emblem] Title · host`) even when single-tabbed. | Duplicate workspace and reading controllers only after product parity (P6–P10), including media, retained bytes, export and cancellation. |
| Graph manifest (`Roster`) | Graphshell Roster derived from `RosterPane` (`cambium::data_grid` + `ProjectionTable` in [src/cambium_pane.rs](../src/cambium_pane.rs)) with viewport-proportional column widths. | `graphshell/host/crates/incipit/src/roster.rs` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`) plus `field_inspection.rs`, `web_tree/grouping.rs`, `query_views.rs`, and `promoted_links.rs`. | Stub `"has no gatherer yet"` tabs in `cambium_pane.rs`; fixed `240 + 360` px grid columns on live viewports; duplicate `web_tree/field_inspection.rs` and `web_tree/query_view.rs` wrappers. |
| Arrangement, physics, and scene studio (`Arrange`) | Graphshell Arrange derived from `ArrangePane` (`cambium::setting_row` over typed specs in [src/arrange_pane.rs](../src/arrange_pane.rs)). | `web_tree/backdrop.rs`, `dynamics_inspection.rs`, `projection_compile.rs`, `projection_compare.rs`, and `projection/{crystal, partition_zoom, contexts, scene_marks}.rs`. | Separate `web_tree/physics.rs` and `speed.rs` trees once shared Cambium physics sections cover both hosts. |
| Resident and co-op graphs | D32: keep `MereView` rendering through its retained surface; source capabilities determine availability and `ContextIndex` drives shared Inspect, Arrange and Memory. | Published records, typed offers, owner validation and the co-op handshake. | Inner toolbar and detail slab, private command paths and duplicate selection. |
| Capture, history, and goal traversal (`Keep` + `Memory`) | Eidetic `capture` (sealed bytes/claims) + `incipit_session::access::AccessRecord` and `graphshell_rdf_trail` (`H-A`). | `goal_surface` and `link_inspection` lifted across local and resident graphs; share capture policy, normalization and durable intake from `ports/graphshell/src/capture.rs`; keep browser permission and event collection at the extension edge. | `BrowsingTrace/v1` as a live parallel history store (keep import-only migration); resident-only lock-in of `goal_surface`. |
| Theme and stylesheet pipeline (`Tabard`) | Turnstone `ApplicationSettingsProvider` + `LiveSettingsHandle` + `themed_sheet` ([src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs)). | `ports/graphshell/src/appearance.rs` CSS-role fallback and custom-mode resolution rules merged into `tabard` / `cambium` where missing. | Static `cambium_shell_sheet()` on live `Roster`/`Inspector`/`Arrange` panes; hardcoded dark RGBs in `ui.rs`; `ports/graphshell/src/appearance.rs`. |
| Djot guest blocks and Alembic workshop | Knot owns inline Djot controls and previews (D42); [src/alembic_workshop.rs](../src/alembic_workshop.rs) for Alembic. | `woodshed_passage` block integration, `vector-sheet` `SheetLeaf` painting in Turnstone's Djot lane, and any missing sealed-epoch lease test from `GraphshellWorkshop`. | The second source editor and independent save path in `block_pane.rs`, standalone `graphshell-alembic` binary and `ports/graphshell/src/alembic_workshop.rs`. |

## Module disposition for `ports/graphshell`

1. **Extract the remaining shared behavior into `graphshell/host/`. Use the existing owners for work already lifted (P0):**
   - `product.rs` (pure `&Graph` / `GraphDelta` product ops, relation labels, and facet/codicil helpers split from `MereHost` callers)
   - Reuse `graphshell-host` field, access and link inspection. Separate the remaining portable `promoted_links.rs` and `responsive_links.rs` behavior from port callbacks.
   - `query_views.rs` (pure `&mut Graph` half alongside `mere-view/query`)
   - Reuse `sheet-leaf::surface_theme` (already re-exported by `sheet_theme.rs`). Extract adapter and preview logic from `block_editing.rs`, `block_pane.rs` and `ports/graphshell/blocks` (D42). The product editor stays in Knot.
   - `projection_compile.rs`, `projection_compare.rs`, `projection_dynamics_compare.rs`, `projection_save.rs`, `node_presentation.rs`, `presentation_binding.rs`. Keep graph inputs and host actions in Graphshell, general scene layout and presentation with Scenograph.
   - Reuse the already lifted `graphshell-dramatis-pane` in `graphshell/host/crates/views/dramatis-pane`.
2. **Adopt through shared views and Turnstone workflows:**
   - `goal_surface` UI integration across local and resident `Memory` / `Resource neighborhood`
   - `web_tree/backdrop.rs`, `web_tree/dynamics_inspection.rs`, and `web_tree/product/projection/*` into `ArrangePane`
   - `web_tree/grouping.rs` into `RosterPane` (`Subgraphs`, D5)
   - `transfer.rs` and `transfer_endpoint.rs` into Turnstone's Sync & Sharing surface
   - `moot_resources.rs`, `practice_workspace.rs`, `practice_disclosure.rs`, `capsule_applet.rs`, and `distillery_w1.rs` as on-demand `SurfaceProvider` panes publishing `ContextIndex` targets
3. **Keep as host or deployment code, not a workspace controller:**
   - Web startup, Cambium web surface binding, browser events, IndexedDB, worker and WebRTC adapters for the full app. Move product choices out of the loader.
   - `viewer.js` / `mount.js` + `graphshell-physics-worker` (`<= 3.50 MiB` gzip WebGL2 read-only presenter, `T5`/`T7`)
   - `web/extension` (`Turnstone Companion` Firefox/Chromium add-on + `capture.rs` / `browser_storage.rs` intake adapter, `H5r`)
4. **Retire after parity gates:**
   - The parked `ports/graphshell/src/mere_host_alembic.rs` adapter is retired. Keep the active [workshop](../src/alembic_workshop.rs) until its operations have working destinations.
   - duplicate `web_tree/{focus_card, scope_navigation, controls, location, navigation, reading, forme, appearance}.rs`

## Unified UI specification

These are Turnstone's selections and defaults. Other Graphshell applications can register different tools, placement, links, projection recipes and command surfaces. The following defaults belong to the stock project wherever the host exposes a slot. Command surfaces D19–D20 protect primary navigation, consent, trust and recovery even when the surrounding project is edited.

1. **Top Chrome Bar (`38px`, three zones):**
   - **Left:** Stone mark (session/window menu), `[< ^/v >]` 2D scope/history cluster, and `Reload/Stop`.
   - **Center:** Centered Address Pill showing the focused tile's address (D10; `max-width: 560px`, flanked by unobstructed `app-region: drag` strips). Activating it or pressing `Ctrl/Cmd+L` anchors the Omnibar popup directly to the pill (`min(CARD_W, win.w - 16px)`), never showing two overlapping address inputs.
   - **Right:** Active-member quick actions (`Keep/Kept`, `Related` popover, contextual media pill) and native-metric window controls. The Panes menu retains tool toggles.
2. **Activity Rail (collapsible, left; shown on fresh interactive profiles, D45):**
   - **Base activities (D124):** [Activity rail and placement](2026-12-29_activity_rail_plan.md). Mark the active tab of the base stack only. A repeated click focuses it.
   - **Commands:** Search, Tabs and Fit. A command is not a placement source.
3. **Primary Stage (`workbench::Workspace`):**
   - Hosts spatial canvases (`Map`, `Overmap`), live document tiles (`Read`), full-table `Roster`, `Shared document` / `Block` authoring, and `Compare` views.
   - Every `Read` tile displays a persistent Tile Identity Bar (`[emblem] Title · host  [Aa] [Find] [x]`) and a warm-neutral default paper/ink fallback for unstyled `genet.livery` documents.
4. **Utility Drawer (`320px` right station):**
   - When summoned outside the rail, auxiliary tools (`Inspect`, `Arrange`, `Memory`, `Relationships`, `Resource neighborhood`) open as tabs in one Utility Drawer instead of halving Stage width.
   - Dock at 900 usable logical pixels or more after rails and zoom. Below that, slide over the Stage as a dismissible overlay (D46). The width and the Stage floor are settings, and dragging the divider sets the width (D117). Dragging a tab onto the Stage with `.forme-drop-cue` promotes it to a Stage split or Lens window.
5. **Asks (D119):**
   - Protocol inputs (`SmolwebInput`, `MicronForm`), trust/identity ceremonies (`GeminiTrust`, `GeminiIdentity`), permissions, and HTTP auth mount at the top of the requesting tile or pane rather than taking over `OmnibarMode`.
6. **Information and theme hygiene:**
   - **Canonical user-facing names** (preserving existing serialized kind tags; no action aliases, D8): `Map`, `Read`, `Overview`, `Roster`, `Inspect`, `Arrange`, `Memory`, `Overmap`, `Settings`. `PaneContent::Registered` always resolves human display names instead of raw `turnstone.*` identifiers.
   - **Progressive provenance:** human labels, domains, timestamps, and verification/audience badges show first; raw UUIDs, `ni:///sha-256`, `blake3`, `mere://saved-source/sealed-v1/...` URIs, raw JSON, and `: none` Inspector rows collapse behind `Evidence & Digests` / `Show empty fields`.
   - **Density-adaptive canvas labels:** show truncated single-line labels under all visible nodes when `<= 40` nodes are in view, culling by priority/focus only on bounding-box collision.
   - **Complete Tabard token discipline:** zero hardcoded dark RGBs in chrome sheets, live `cambium_sheet(&appearance)` across every Cambium pane, consistent `10px 14px` container padding and `6px` control-row gaps, and distinct `Primary`, `Neutral`, and `Destructive` button treatments.
7. **Browser basics (D9–D12):** what a person needs to browse, each with one home.
   - **Words:** a *page* is mounted in a *tile*; a *tab* is the handle a tile may show (D9).
   - **Address:** the centre pill shows the focused tile's address and edits it in place (`Ctrl+L`); the bottom row shows a hovered link's target and load status (D10).
   - **Search:** the Omnibar orders suggestions by the surface that held focus, and what Enter does with plain text is a setting the mere carries: web search from a tile in a Turnstone mere, the mere's own graph elsewhere, through a provider chosen in `Settings` (D11).
   - **Navigation:** Back, Forward and `Reload/Stop` stay in the bar at every width; `Keep` bookmarks. A trail is a path through visits. Open `Memory` to review visits, recall material or manage retention (D55).
   - **Tiles:** `Ctrl+T` new, `Ctrl+W` close, `Ctrl+Tab` next, `Ctrl+Shift+T` reopen, `Ctrl+N` new window (D12).
   - **Links:** a right-click on a link offers open in a new tile, copy address and keep; elsewhere on a page it offers the page's commands.
   - **Downloads:** an indicator in the bar while one runs, and `Ctrl+J`.
   - **Trust:** the pill carries the connection's state beside the address.

## Phases and done-conditions

### P0. Adopt the Graphshell workspace and shared views from both trees
Apply the [native disposition](#native-source-disposition) and the
[port disposition](#module-disposition-for-portsgraphshell) together.
Move reusable behavior into Graphshell's host libraries, consume it here
and retire the matching private paths. Existing pure graph transformations
are one part of this work (D6). Keep permissions, journalling and effects
with the actual owner. A projection submits to that owner; it is never a
substitute for write authority.

- **Built so far:** `sheet-leaf::surface_theme`, `incipit::relations`, `graphshell-host::{access_inspection, field_inspection, link_inspection, goal_surface}`, and `graphshell-dramatis-pane` lifted (`graphshell` `5080254c`); root `turnstone` Cargo dependency on `ports/graphshell` removed (`178feea3`).
- **Shared with native:** Platen owns the outer pane model and transfer; Turnstone owns the shared presentation and Roster. See [current findings](#findings).
- **Still owed from native:** remaining W0–W8 adoption across the native disposition, including the conditional identity cost check in P11. Keep executable and browser startup outside the library.
- **Still owed from the port:** complete the shared operations and views in their existing owners (D6):
  1. `ports/graphshell/src/product.rs` pure graph/facet/codicil helpers (`add_address` and Pure-`&Graph` product reads split from `ProductHost` / `MereHost`).
  2. `ports/graphshell/src/promoted_links.rs` (`PromotedLinkInspection`, `LinkDrift`, `WriteCorrelation`, and pure `&Graph` comparison reads split from `GraphshellApp<B>` journal writes).
  3. `ports/graphshell/src/query_views.rs` (`save_with_access`, `QueryFreezeCorrelation`, and projection link-mark helpers over `&mut Graph`, alongside `mere_view::query` which already lives in `graphshell/host`).
  4. `ports/graphshell/src/{projection_compile, projection_compare, projection_dynamics_compare, projection_save, node_presentation, presentation_binding}.rs` so `ArrangePane` (P4) and `ports/graphshell/web` call one implementation.
  5. Extract typed adapter calls and reusable `SheetLeaf` preview rendering from `ports/graphshell/src/{block_editing, block_pane}.rs` and `ports/graphshell/blocks` for the Knot surface (D42). Leave document ownership with the current session.
- **Done when:** neither Graphshell nor the root `turnstone` package depends on the old application. Verify the shared components independently, then exercise them through Turnstone on both hosts. Local graph operations and `MereHost` use the same extracted transformations subject to their respective authority. Verify the port against those libraries while it still ships. Remove duplicated native and port implementations as each replacement meets its product checks; P6 governs final retirement.

### P1. Stylesheet, vocabulary, and layout papercut consolidation
Route Turnstone Cambium panes (`Roster`, `Inspector`, `Arrange`, `Settings`) through live Tabard tokens, remove hardcoded dark RGBs in chrome sheets, add container padding, button-row gaps, and destructive button styling, fix `PaneContent::Registered` human display-name lookup, add clean `.frisket-tabbar` header separation, clamp `Omnibar` and `DecisionCard` widths to `win.w - 16.0`, fix merged-toolbar `ChromeMenu` height math, and make `Roster` grid columns viewport-responsive.
- **Done when:** unit tests verify human pane labels (`Settings`, `Arrange`) while preserving `turnstone.*` tags, narrow (`720px`) and wide (`1440px`) chrome layouts clamp `Omnibar`, `DecisionCard`, and `ChromeMenu` within the window without clipping, `Roster` scales column widths cleanly across narrow and wide viewports, and live light/dark Tabard tokens cover chrome and Cambium panes with workspace `cargo test`, `cargo clippy`, and `house` checks green. Landed 2026-12-01 (`5babec59`).

### P2. Stage + Utility Drawer architecture and Omnibar de-modalization
Add the bounded `Utility Drawer` station (`320px` docked or overlaid, tear-outable with `.forme-drop-cue` previews), support the collapsible `ActivityRail` and 3-zone Top Chrome Bar, rename `Gloss` to `Overview` across UI labels and `.scn` scripts (D8), move chrome-placement toggles into `Settings`, and migrate protocol/trust/rename prompts out of `OmnibarMode` into Asks (D119).
- **Built so far:** Fresh interactive profiles take the project's rail default. Existing layouts retain their settings, including the old hidden default. Inspect, Arrange, Memory and Resource neighborhood share the utility stack. Its placement uses the post-rail workspace and zoom rather than saving a proportional split. Places / Co-op has one rail entry. Places and Settings own their status filters. The Places pane hosts the session rename and Place text prompts.
- **Still owed:**
  1. **Rail and drawer (D45–D47):** qualify desktop and web startup, saved layouts, dismissal and `.forme-drop-cue` tear-out previews against the [measured workspace](../src/chrome_view/workspace_area_for_window.rs). At normal zoom test one pixel below, at and above 900 without rails, 956 with activity, 1044 with document navigation and 1100 with both. Repeat at non-default zoom. Switching to Places / Co-op must leave the drawer alone and reuse the base (D124).
  2. **3-zone Top Chrome Bar, `Overview` vocabulary (D8), & placement settings:** center the bounded `560px` Address/Scope Pill with flanking `app-region: drag` strips (suppressing dual overlapping inputs when Omnibar opens), retire workspace tool toggles from the top bar in favor of `ActivityRail`, move `Toolbar at bottom` and tab-edge placement toggles into `Settings`.
  3. **`OmnibarMode` de-modalization ([src/ui/omnibar_mode.rs](../src/ui/omnibar_mode.rs)):** migrate protocol and trust ceremonies (`SmolwebInput`, `SmolwebSubmission`, `MicronForm`, `SmolwebSubmissionResult`, `GeminiIdentity`, `GeminiTrust`) into Asks generalizing `DecisionCard`, with the focus, no-tile and background-tab rules in D98, D106 and D112. Keep `Address`, `CapturedPages`, `CatalogueSites` and `SavedSources` (D48), and add kept-page search (D123). Verify the same filters, keyboard access and return of focus at the new destinations.
  4. **Browser basics (Unified UI §7; D9–D12):** page/tile/tab wording across bar, menus and palette; the address in the pill; focus-ordered Omnibar suggestions with a per-mere default Enter action and a web-search provider setting; the conventional chords from one table; `Reload/Stop` and `Keep` kept at compact width; a link context menu; a downloads indicator; a connection-state mark.
- **Done when:** summoning the D3 drawer tools tabs them inside a `320px` Utility Drawer and resizing across the agreed P2 breakpoint preserves the active tool, focus and Stage layout, `Overview` replaces `Gloss` in UI labels and `.scn` runs, `OmnibarMode` no longer handles text prompts or protocol decisions, Gemini trust / Smolweb input prompts survive tab switches as Asks on their tile, and a person can open an address, search, go back, open a link in a new tile, close and reopen a tile, keep a page and find a download from the bar and the D12 chords alone at `1024px` and `1440px`.

### P3. Connect resident and invited sources to the shared tools
Bind through Graphshell's source and offer resolution (W2–W3). Preserve D32's retained renderer. Route Inspect, Arrange and Memory requests only through supported operations. Keep the product's sharing choices, access prompts and routes here.

Publish `GRAPH` and `MEMBER` plus the focused record through Cambium's surface contract into `ContextIndex` (D1, D4, D7); render `PortableCardV1` fields and `chirograph` JSON-Schema `Record actions` in native `Inspect`, route layout selection through `Arrange`, connect kept-page search to Recall in `Memory`, and unify the Sharing/Custody controls (*Local* · *Personal Sync* · *Invited Co-op* · *Place*).
- **Built so far:** `cambium::SurfaceRecord` and `RetainedSurfaceSession::published_record` landed in `graphshell` (`10a0a051`; D4, D7), with Turnstone's `ContextIndex::publish_record` / `resolve_record` + [src/resident_graph/record.rs](../src/resident_graph/record.rs) cut landed (`9fb5f022`): `ExternalRecordMirror` and `context_mirror.rs` are deleted and `Inspect` reads the followed pane's record (D1).
- **Record actions.** Native `Inspect` renders the offers from the followed resident or invited record. The graph owner validates the submitted form against its target and revision. The Windows scenarios exercised resident Open, invited Rename, stale drafts and revocation. [Native acceptance](2026-12-02_browser_graph_actions_plan.md#native-acceptance)
- **Arrange (D49).** Resolve layout offers through the same binding as Inspect. Dispatch the requested mode with the source identity, view, revision and binding generation. Reflect the owner's accepted state. Refusal, source replacement and a late reply after switching A → B → A must not change the current layout.
- **Still owed.** Include resident kept-page search, the kept copy and kept links (D108–D111, D122, D123) and `goal_surface` traversal, unify *Local* · *Personal Sync* · *Invited Co-op* · *Place* controls, and retire `MereView`'s inner toolbar and detail slab once their actions are reachable through the shared tools.
- **Done when:** `mere://resident/<domain>` and `Invited graph` drive native `Inspect` (including `Record actions` submission and stale-revision refusal), `Arrange`, and `Memory` through `ContextIndex` (D1, D4, D7) without `ExternalRecordMirror` and without `MereView`'s inner toolbar or `104px` detail slab, and N1/N2 resident and co-op scenarios pass.

#### Memory and the Eidetic lifecycle (D55)

**Memory** shows what Turnstone remembers, why it is still here, what it costs and which operations the owner allows. **Recall** finds something in that memory. A **trail** records the path taken through visits; preserve the [Compass distinction between page and trail](../src/scope_navigation/presentation.rs).

Use the existing D3 drawer slot. Update the pane label, rail, menus, command descriptions, shortcut help, accessible names and UI scenarios together. Keep [`turnstone.trail` and its stored config and view keys](../src/panes/registry.rs), layouts, command IDs and trail navigation intact. A restored workspace must open one Memory pane in the same position, with its previous binding.

| Earlier idea | What belongs here | What stays elsewhere |
| --- | --- | --- |
| Graphshell's Index / Spine (`2026-06-06_peripheral_panes_architecture.md`) | One searchable outline of visits, recently touched items, matches and destinations to reopen | The workbench owns open tiles and saved arrangements. Roster owns graph inventories. |
| Early Alembic (`2026-06-24_alembic_implementation_plan.md`) | Recover Recent, Saved and the old Engrams list (now graph codicils). Reopen an admitted snapshot as a session. Distinguish a bookmark, an offline page and a graph snapshot. | [Alembic](../src/alembic_workshop.rs) builds evidence briefs from admitted versions. Historical graph revisions are distinct from a person's visits. |
| [Trail](../src/trail_view.rs) and [browsing memory](../src/trail_memory.rs) | Recent visits, the focused member's path, kept versions, search and recovery of removed nodes and sessions. Preserve the identity of each visit and version. | Eidetic supplies browsing memory. Graph and session owners determine what a person can recover. [Overview and Inspect](2026-07-20_gloss_composite_pane.md) keep the old Steward downloads and Apparatus analysis respectively. |
| [Djinn-backed resident sources](../src/resident_graph/kept.rs) and invited graphs | Search the allowed source and open a hit in its original context. | Djinn mediates resident access. Each source decides what it discloses and what can be retained. |

**What to reopen.** The [earlier Turnstone mapping](2026-07-15_turnstone_surfaces_in_cambium.md) put Alembic's list beside Trail and Roster. Use `incipit_session::graph_codicil` and Pandect's hooks to list and open the snapshots the surface admits. A saved query re-runs under current access (P4); a frozen result presents the permitted past material; a codicil reopens a graph. Offer actions for each kind rather than treating them all as visits.

**Lifecycle controls.** Project the owner's state for the selected session, graph and source. Show what is stored locally, what is merely referenced, the applicable policy, measured usage and the reason an action is unavailable. Reuse the existing actors and stores. Turnstone owns presentation and permission decisions, not a second memory database.

| Operation | What the person can inspect or change |
| --- | --- |
| Record and capture | Distinguish a visit (address, title and path), a bookmark, cached content and a captured version. Show source, capture policy, time and availability of the exact bytes. Offer explicit capture where permitted. |
| Recall | Reuse the [recall operation](../src/trail_memory.rs) from Memory and the omnibar. Open a hit in context or its retained version. A result opened in Table and Map follows D56. Searching alone records neither a visit nor a capture. |
| Manage retention and space | Show short-term and promoted counts, last use and reasons for eligibility. Expose the existing forever, days and session-count policies. Show promotion by content tag and the effect of removing the last tag. A spatial pin does not promote a node. Account separately for caches, explicit retained copies, snapshots and recoverable material. Distinguish unknown usage from zero and a quota from free disk space. |
| Save and consolidate | List, inspect, save and reopen admitted graph snapshots (codicils). Preview proposed relationships between successive snapshots, including the basis for the match. Accepting consolidation links their lineage; the originals remain available. |
| Free cached space | Preview eligible cached content and unused images, including shared references and protected entries. Report what was actually reclaimed. Eviction must not erase graph facts, visits, sealed captures, retained copies or codicils. |
| Remove, recover and retire | Show removed nodes and sessions with their respective recovery actions. Restore a node by its original ID. Distinguish removal from permanent retirement of the recovery record and any associated archived world. Name exactly what a purge covers and what survives. See the [recycle contract](2026-07-20_recycle_bin_athanor.md). |

**Application boundary.** Use the owner's proposal and apply operations where available. A preview is read-only. Bind it to the owner, scope, revision, policy and affected identities. Revalidate before applying. If the person has since tagged, recovered or otherwise protected an item, refresh the proposal instead of applying stale work. Show actual counts, partial failures and the new storage reading. Surface existing automatic work and its trigger; this ruling adds neither an automatic purge schedule nor a new retention period. A remote search grant alone never permits storage changes.

**Recall across sources (14C, preferred model).** Search admitted local records and retained material offline. Navigation by itself does not save a page body. Offer live queries against explicitly selected, authorized owners; show who will receive the terms. Do not broadcast a private search on each keystroke. Keep origin, resource or visit identity, version, coverage and available actions with each hit. Combine equivalent hits by identity and version, never just URL. Distinguish offline, incomplete, revoked and empty results. Recheck access on open and recovery; discard late replies, and drop inaccessible results on revocation. Test two visits to one address, two kept versions, an address without bytes, offline reopen, removed-node and session recovery, reopening a codicil and loss of a live grant.

**Memory done when:** restore a pre-rename layout, follow a trail and recall a captured version offline. Verify the same result from the omnibar. Exercise promotion, policy changes, usage, snapshot consolidation and reopening, removal and recovery, and permanent retirement. Compare predicted with actual changes. Repeat with a stale proposal, a cache key shared with a protected record, failed storage writes, a locked profile and a revoked remote grant. Confirm that unrelated records and copies survive, capabilities reflect the host and the pane does not expose unreadable material.

### P4. Populate `Roster` and `Arrange` from shared Graphshell modules
Adopt W4–W5 in the Turnstone catalog. In the shared views, wire `incipit::roster` (`build_link_rows`, `build_subgraph_rows`, `build_field_rows`), `field_inspection`, folds/subgraphs (D5), `query_views`, and `promoted_links` into `RosterPane` (`Nodes`, `Links`, `Subgraphs`, `Fields`, `Table`; query across all five), and wire `sceno-backdrops`, `dynamics_inspection`, `projection_compile` / `projection_compare`, and `crystal` / `partition_zoom` / `contexts` into `ArrangePane`.
- **Built so far:** `Links` and `Fields` tabs populated via `incipit::roster::{build_link_rows, build_field_rows}` and `graphshell_host::field_inspection::field_roster` over one shared grid helper (`9975bec9`, `79ab852b`); tab renamed to `Subgraphs` (`d6218e98`); active-fields summary line added to `ArrangePane`. [Shared Subgraphs](../src/panes/roster/subgraphs.rs) lists selection folds and the runtime's `SessionSubgraphs` index separately. [Native loading](../src/roster_view/subgraphs.rs) reads the session file; the browser attaches a live default index to each restored graph.
- **Still owed:**
  1. **`Subgraphs` (D5, D51, D59):** show [active relationship folds](../ports/graphshell/src/web_tree/grouping.rs) from `FoldViewState` over `HostDatasetV1` beside native folds and explicit session subgraphs in the shared view. Test coincident membership without conflating identities, provenance or actions. Verify linked membership drift and edits across restore.
  2. **Query and sorting (D52):** lift [query operations](../ports/graphshell/src/query_views.rs) alongside `mere_view::query` (save, freeze, projection marks). Connect existing header sorts to the shared reading, include Subgraphs when populated and expose `promoted_links` inspection and drift on link rows.
  3. **Full `ArrangePane` controls:** wire `sceno-backdrops` (`web_tree/backdrop.rs`), live `dynamics_inspection` force/pace/eligibility readouts, `projection_compile` / `projection_compare`, and `crystal` / `partition_zoom` / `contexts` / `scene_marks` controls into `ArrangePane`.
- **Done when:** all `Roster` tabs (`Nodes`, `Links`, `Subgraphs`, `Fields`, and `Table`) render live graph data with working column sorting and zero horizontal clipping across `320px`–`1200px`, and `Arrange` applies backdrops, context rules, Crystal/Partition zoom, and live dynamics/refusal readouts.

**Physical layers (D61, D65–D68).** [Arrange](2026-12-20_simulation_layers_design.md) edits layer rules stored in the Mere. Reuse the reading and occurrence keys below. Test 1, 3, 4, 17 and 33 layers, independent pins on two appearances of one page, a boundary that excludes only nonmembers, isolation with long-range forces, and local replay after sharing and revocation. These are test sizes, not product limits.

#### One result, several presentations (D52, D56)

A query is an operation on the bound source or an existing result. The five tabs are ways to examine it. Table can change its ordering and filtering while Map, a second table and other compatible panes use the result. Closing Table must not destroy a result another pane follows.

**Proposed contract.** Apply Graphshell W2–W5 and the command plan's C1a reading and context bindings. Mere or the source owner evaluates queries. Turnstone admits browsing sources and handles their actions. Adapt [saved linked queries](../src/linked_queries.rs) rather than storing live grants in portable definitions.

1. **Definition.** Identify the source, input derivation if any, query and parameters, projected fields, filter and sort keys. Use Cambium's `ProjectionDraft` / `Reading` for compatible operations. Keep display groups distinct from aggregation. Refuse cycles. A change creates a new revision; it never rewrites the source graph.
2. **Result.** Evaluate once per definition, admitted source revision and access scope. Preserve typed solution bindings (including unbound fields), occurrence identity, rank, source references, missing members and coverage. A distinct member set is an additional index for graph consumers. Two rows referring to one member must survive. Use explicit tie keys for reproducible pagination or mark order as partial.
3. **Binding.** Publish a reference to the reading and its revision through workspace context. Signal only that it changed. Linked panes read the same result, rather than notifying one another or evaluating once per pane. Drop obsolete replies. Column widths, scroll, camera and selection are independent unless explicitly linked.
4. **Projection.** Map each occurrence to its member, link, field or subgraph by source identity, never by row number. Where several rows map to one node, preserve all ranks for inspection. A map can show numbered marks or a ranked path without replacing a hand arrangement. Surface unsupported mappings and incomplete results. Save the definition for re-evaluation; freezing retains a permitted result and its provenance.

**Follow by derivation (D56).** Opening another presentation of a result carries its reading ID. Resolve that ID to the current admitted revision. Independent openings of the same graph have their own readings, even if the query text happens to match. Show which views will change when editing the shared definition. Detach copies the definition under a fresh ID, excluding current values and grants. Closing the editor does not orphan followers. Persist the reference, then re-admit each follower on restore. An unavailable reading stays visibly unresolved rather than silently following the focused graph.

A [source pin](../src/pane_binding.rs) holds the graph or member steady as focus moves, but the data can still change. Freezing saves an authorized result at a revision. Recheck admission on every binding and restore.

**Interchange.** An [RDF graph](https://www.w3.org/TR/rdf11-concepts/#section-rdf-graph) is a set of triples. Use [SPARQL SELECT with ORDER BY](https://www.w3.org/TR/sparql11-query/#solutionModifiers) for ordered bindings, preserving multiplicity unless the query changes it. Exchange these as [SPARQL Results JSON](https://www.w3.org/TR/sparql11-results-json/). To express order in RDF, represent ranked occurrences explicitly. A `CONSTRUCT` graph or a set of member IDs alone cannot carry row order. Pane coordination is a workspace decision, not a SPARQL rule.

**Done when:** sort and filter in Table, switch through all five tabs and compare two simultaneous followers with the same result revision. Exercise duplicate members, ties, unbound values, paging, a changed source, revocation and closing the editor. Confirm one evaluation per admitted shared revision, unchanged manual node positions and correct ranks. Detach one follower and edit the other. Reopen the workspace and verify that the detached reading, an independent view of the same graph and a frozen result remain unaffected. A deliberately set-only adapter must fail the duplicate and order checks.

### P5. Progressive provenance, canvas/tile legibility, and Djot guest blocks

**Canvas comparisons (2026-12-20).** D130 and [P5a](#p5a-arrange-and-read-from-either-side-of-a-forme)
settle the compact and expanded presentations. Specific dimensions
and field effects remain choices.
[Stack](https://stackbrowser.com/) puts cards side by side. [Marble](https://marble.surf/)
uses a free canvas. [Kosmik](https://kosmikapp.substack.com/p/making-a-web-browser)
allows moving, sizing and grouping pages. [Horse](https://browser.horse/)
keeps the navigational tree while windows move independently.
[Hominis](https://hominis.eu/) separates the canvas from single-page focus.
For Turnstone, compare opening a page instance beside its source, a compact
Forme footprint with an expandable stack, and an expanded region excluding
nonmembers. Keep graph membership, instance history and per-pane camera
independent. Repulsion would change placement; a stack can preserve it.
Compare tab widths with a full active title and compact inactive labels.
Exercise keyboard activation, close, drag, overflow, zoom and focus return.
Use the integrated workspace before choosing geometry.

Render sealed citations and saved-source links as human provenance chips with expandable `Evidence & Digests` disclosures, hide `: none` Inspector rows behind `Show empty fields`, enable density-adaptive canvas labels (`<= 40` visible nodes), add persistent Tile Identity Bars and theme-derived paper fallback in `Read`, bring `vector-sheet`, `block-adapter` and `woodshed_passage` into the shared Djot lane, and complete `AccessRecord` chronology unification (`H-A`).
- **Built so far:** `InspectorPane` collapses secondary `: none` rows behind `"Show N empty fields"` (`aria-expanded`) while keeping empty-state `"Focused node"` / `"Content state"` visible (`dbaa31d9`).
- **Paper fallback (2026-12-15):** unstyled Livery pages and standalone text now follow
  the theme, with a separate Theme/Warm choice for Reader. Gemini and Gopher keep
  their site colours. See [Cambium's paper plan](https://github.com/merely-made/cambium/blob/main/design_docs/cambium_docs/implementation_strategy/2026-12-10_paper_fallback_plan.md)
  D7, D12, D14 and D17–D21 for the settings, routing and contrast rules.
- **Still owed:**
  1. **Human provenance chips & `Evidence & Digests` disclosure:** format sealed citations ([src/shell/reader_note_citations.rs](../src/shell/reader_note_citations.rs)), `mere://saved-source/sealed-v1/...` links, and raw digests (`ni:///sha-256`, `blake3`, UUIDs) across reader, Knot notes, and Inspector as human provenance chips (`title · host · timestamp · badge`) with digests collapsed behind `Evidence & Digests` + one-click citation copy.
  2. **Density-adaptive `Map` node labels:** render truncated single-line labels beneath all visible nodes through Scenograph using Cartography's graph inputs and Turnstone's density preference when `<= 40` nodes are in view, culling only on bounding-box collision. A `Settings` switch, on by default, turns this off (D114).
  3. **Persistent Tile Identity Bars in `Read`:** replace bare singleton headers in `WorkbenchPane` with persistent `[emblem] Title · host  [Aa] [Find] [×]` identity bars (updating `singleton_cells_hide_strips_and_keep_one_header_close_per_reading` to the new contract).
  4. **Inline Djot guest blocks (D42):** connect the [Knot surface](../src/knot_document_surface.rs) to the port's [typed adapters and preview](../ports/graphshell/src/block_pane.rs). At the selected block, offer the admitted adapter's commands and render its preview, including `vector-sheet` and `woodshed_passage`. Key requests to the document, revision, block and grant. A preview never commits an edit. Apply accepted changes once through the document owner. Ignore late replies after selection changes, intervening edits, revocation or close. Preserve the source and explain disabled commands when an adapter is missing or refused.
  5. **`AccessRecord` chronology cutover (`H-A`):** make `incipit_session::access::AccessRecord` / `graphshell_rdf_trail` the sole live chronology writer, feed `trail_memory` recall minting (`src/trail_memory/recall_index_mint.rs`) without writing new live `BrowsingTrace/v1` segments, and retain `BrowsingTrace/v1` strictly for legacy import. D99–D101, D103–D105 and D115 say what a visit records, where it is filed and who receives it.
- **Done when:** reader/note citations display human provenance chips with digests collapsed by default, a 15-node `Map` labels every non-overlapping node, split and singleton `Read` tiles display per-tile identity bars and paper fallback, native and web Turnstone both preview and edit an inline Djot guest block, undo it and reopen the saved source through the same document owner, and `BrowsingTrace/v1` is import-only.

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
application and action identities separate from file type. For D42, check
that unknown blocks round-trip as text and that a stale preview cannot
change a newer edit or create a second undo entry. Replace the old `field.knot`
scenario with a native fixture and actual native effect dispatch; changing
the extension alone misses parser and dispatch differences.

**Done when:** exercise both formats through real local tiles on the pinned
dependencies. Verify exact saved bytes, dirty checkpoint and base after
restart, rejection of stale completions, independent historical Inspector
and safe return to live. Require actual included and evaluated output with
consent, denial without execution, and a legacy file left untouched.

### P5a. Arrange and read from either side of a Forme

**D130, design.** Map and Read are two editors of one arrangement.
The labels and gestures below are proposals. Use Graphshell pane workspace
W4a for the arrangement, `primitive-representations` D48 and D49 for
the forms and bodies, and [simulation layers](2026-12-20_simulation_layers_design.md)
for contact, links and field effects.

#### Map to Read

Open Map. A small **Coast** footprint shows the actual split lines and
one mark per visible stack. The two marks for **Tides** refer to the
same page at different passages. Its search result still occurs once
when the reading groups by document. Expand the footprint in place.
Keep the camera and unrelated graph positions. Reveal the two page
views, the stack behind one of them and the dividers. Only selection,
focus or an active drag brings up handles and target guides.

| In Map | In Read |
| --- | --- |
| Drag the **Harbor** page to the lower edge of the right cell | Preview a lower tile under the chart. Only that branch splits |
| Move the same drag to the center | Preview a tab in that stack. Show its insertion position and which tab will be active |
| Drop, then widen the left cell by dragging the divider | Apply the chosen operation once. Both surfaces use the new split proportion, subject to local minimums |
| Select the chart handle and choose **Work here** | Route input to that showing on Map. Read retains its place, active tab and independent layout context |
| Collapse Coast | Leave the arrangement and reading positions intact. Release the large presentation and restore the compact footprint |

A page mark identifies a source. Dragging a tile by its grip identifies
a particular view. For an already open page, **Open** focuses the existing
view under D70 and D77. If a drop could move either of two views, show
the candidate passages and **Duplicate view** before changing placement.
An explicit duplicate gets a separate view and live session under D82
and D86. A pin on an ordinary map occurrence stays put.

#### Read to Map

Keep Read in the base pane. Use **Open beside** for Map, or switch
activities on the rail. Pull the chart's tab onto the right side of
the introduction. A thin seam on Map tracks the proposed division in
the same Forme. Change the split in Read and the seam follows. Reorder
tabs and the stack's exposed face and tab order follow. A collapsed
Forme updates its miniature without opening itself. The other view of
Tides keeps its reading position throughout.

Dragging a tab to bare canvas needs an explicit intent. **Show on Map**
places a free occurrence referring to that source and leaves the tile
open. **Move tile** requires a destination Forme and a validated transfer.
A tear-out uses D71. Preview these outcomes separately. An ordinary
link drag still carries a link. None of these gestures should silently
close a page, copy a browsing history or change graph membership.

The usable arrangement can include Map itself. Show a bounded locator
for the containing Map when it appears inside its own Forme. Follow the
path back to the real pane. Cut recursion by arrangement and view path,
including indirect cycles. Do not start another renderer or input loop.

#### Reading inside a mark

A heading index, a captured page and a live document are different
uses of the same space. For **Tides**, a heading can reveal the linked
paragraph in the page beside it. A miniature overview shows where the
current reading lies in the page. A captured viewport scrolls through
only the retained extent, with a clear limit if only one frame exists.
It never runs scripts, submits a form or claims freshness. Expose
capture time, source and missing sections in Inspect. A live view is
available only where the host can present an admitted session.

Use one input owner. Outside an engaged view, wheel and pan belong to
Map. **Work here** or keyboard entry gives the chosen tile its own
scroll, selection, links, text input and accessible descendants. At
a scroll limit do not spill into camera zoom. Return to Map after the
inner view releases its own modal interaction or text composition.
Keep a visible frame grip and a keyboard exit. A drag on the grip
moves the view. A drag inside the page selects its text.

If Read is visible too, the same live showing has one interactive
presenter at a time. Transfer presentation with its reading anchor and
focus when supported. The other location can show an identified passive
preview. Where transfer would abandon an edit or the engine cannot
move a session, offer **Focus in Read**. A lost grant clears private
previews, text and accessible names. A resource budget can demote an
idle view, never silently discard unsent input. Map zoom, inspection,
scrolling a capture and previewing a split create no navigation visits.

#### One edit, two projections

Resolve each edit against the Forme, revision, view ID, tile ID, target
group or divider, and the frame that was picked. Convert a Map pick
through the inverse camera and Forme transforms. Convert a Read pick
through its measured content bounds. Both target the same operation on
the split tree. Exclude chrome and divider width before deriving a ratio.
Pass the proposed tree through the existing workbench solver. Show both
previews from that candidate. Never reconstruct a tree from rectangles.
Reject stale targets after another split, replacement or loss of access.

Personal edits save once on completion under D74. A named or shared
edit uses one draft across both surfaces. Escape cancels the current
gesture. Undo reverses one layout gesture. Discard restores the base
arrangement while leaving document edits and live reading state intact.
Apply publishes the reviewed arrangement once, including the outer
panes and inner tiles under D85. A failed write keeps the draft. In a
narrow window, D72's switcher preserves the intended split on Map.
Resizing, expansion and a change of focus never overwrite the tree.

#### Spatial rules in use

- **Reading queue.** Place a **Review** field next to Coast. Its tray
  follows the current members. A clip pulled near it can still be outside.
  Drop a tray entry on an edge to open that particular result in Read.
  A changing query alone cannot replace the page under the reader.
- **Concordance.** Bind a tile to a selected passage. The corresponding
  link fans out to occurrences of the same quotation in other documents.
  A second tile follows a chosen occurrence. Follow the saved citation
  separately from a computed match.
- **Compare.** Attach a region to the right slot so resizing the split
  changes the candidate set. A second region fixed to the world serves
  as a control. Label a boundary sweep as layout movement. A layout
  preview never fires a field entry action. Committing a split alone
  cannot opt into automation.

**Done when** on desktop and web, drive the example from each side with
pointer and keyboard. Compare the same normalized tree, stable view IDs,
tab order, history and reading anchors after reopen. Exercise a second
Tides showing, a center drop, an edge drop, a constrained window, a
self-containing Map, draft discard, a concurrent edit, a locked source,
a one-frame capture and an unsupported live transfer. Verify the
projected changes against the actual affected views. Inspect, zoom and
collapse must leave graph facts, pin ownership and visit counts alone.

### P5b. Compose fields on Map

**Design.** Keep the Coast arrangement from P5a. Open **Map** beside
**Read**. Put the introduction to Tides above Harbor on the left and
leave the tide chart working on the right. A single document now has
two places on the canvas. That makes the difference between a page and
a showing visible without needing an abstract example.

The shared rules live in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-10-28_dynamics_grammar_plan.md`
C2a, D4–D8 and the program contract in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md`
C8. Use the existing [simulation layer identities](2026-12-20_simulation_layers_design.md#from-browsing-to-bodies)
and the [browser inspector](../ports/graphshell/src/web_tree/field_inspection.rs).
The operations below are proposals for desktop and web.

#### A citation desk

Draw **Desk** around the working material. Move a second field,
**Lens**, across it. Every eligible showing in both automatically
receives the combined local effects at each sample. This works before
selection, wiring or saving.
Inspect the overlap directly or from the region list. A separate set
operation can publish the result to another field or a pane.
Use **Both**, **Either**, **Desk only** or **Exactly one**. Choosing a
different key can change the answer even with both shapes stationary.

| Candidate | In Desk | In Lens |
| --- | --- | --- |
| Tides, introduction | Yes | No |
| Harbor | Yes | No |
| Pilot | Yes | Yes |
| Chart | No | Yes |
| Tides, tide record | No | Yes |

Pilot alone receives both local responses. The two Tides showings each
receive one. **Both by occurrence** finds Pilot. **Both by page** also
finds Tides. Joining by page never transfers a force to the other view.
For a page join, resolve each field's occurrences to distinct source IDs
before intersecting. Keep the two contributing Tides views in Inspect.
Collapsing an occurrence intersection to pages afterwards cannot recover
Tides. With occurrence keys, Either has five results, Desk only has two
and Exactly one has four.

Keep **Both by page**. Connect the result to **Outgoing citations**,
choose the link tag **verify**, then connect **Targets** to a
**Sources** field beside the reading tiles. Give it local appearances
ordered by publication date. Bind its selected result to a reference
tile. Each stage has a preview and an address you can follow backwards.

```text
Illustrative readings for one complete sample

Desk.pages ∩ Lens.pages        Pilot, Tides
Outgoing citations             c1 Tides → Almanac, c2 Tides → Almanac,
                               c3 Pilot → Almanac
Citations tagged verify        c1, c3
Sources by cited page          Almanac, with two reasons
```

The Almanac can be far outside both shapes. The Sources field presents
its own reference to it. Select **Almanac** to reveal both incoming
passages. Move Pilot outside Desk. The row stays in place with one
reason. Change the join to **Both by occurrence** and it leaves the live
result. The already opened reference, an unsent annotation and the tide
chart keep their positions. A live result can change without navigating
a page. Losing permission to the reference itself still clears protected
content. A wire may update another app only through a separately admitted
reading.

#### What else you could build

- **A movable concordance.** Bind a selected passage to a phrase search
  over the pages in a lens. Feed matches into a margin beside the live
  page. Align quotations by the referenced line. Fan out one result to
  its surrounding paragraphs. Computed matches and saved citations get
  different handles. Dragging the lens away restores the ordinary faces.
- **A two-dimensional reading list.** One field pulls loose references
  toward columns by year. Another places them in rows by source. A
  third lens reveals the headings of unread pages in the cell under it.
  A missing year gets an explicit unsorted lane. A pinned page can be a
  match even while staying outside its suggested column.
- **A comparison bench.** Attach a field to the right Forme slot and
  freeze a permitted baseline from the world beside it. Route additions
  and removals to two lists. Widen the tile to change the live sample.
  Preview the difference in the same draft. Discard restores the slot
  without withdrawing a citation or acting on the boundary sweep.
- **A current through the reading queue.** Count unresolved references
  around each loose page. Smooth those counts into a density field.
  Feed its gradient into a weak attraction on another admitted layer.
  A busy area draws related notes close. A separate current carries
  them along the desk. The page being read remains pinned. The next
  tick samples the completed motion. A probe shows both contributions
  even where they cancel.

#### Placement and layers

Pick Pilot inside Desk and Lens. Inspect its active fields, sampled
values, constraints and resulting motion. Move it toward one edge.
If Lens fades toward that edge, its pull weakens continuously while
Pilot still belongs to both fields. A change of strength alone does
not fire an entry action. A pin can prevent motion while keeping the
reading live.

Let Desk arrange by date and Lens by source. Assign date to columns
and source to rows. Pilot can satisfy both at their intersection.
For soft preferences along one axis, both pulls contribute according
to their local strength. Two incompatible exact maps automatically
produce temporary Date and Source layers under Graphshell D8.
Their Pilot showings resolve to one document. Preserve each reading
position, pin and local body when switching between them. See P5c.

Use [Layers](2026-12-20_simulation_layers_design.md#seeing-and-connecting-layers)
to overlay the maps, view either alone or compare them in separate
panes. Send the **verify** filter from one layer to the other, or
send just the matches. The former can find citations unique to the
recipient. The latter can only match the named identities. Keep
cross-layer forces separately controllable.

#### A moving reader

Place a **Probe** in the citation desk. It is an entity with its own
state. Move it by hand, or let the layer carry it along a reading route.
At each sample it reads the number of distinct citations marked
**verify** nearby. Its face can show the count, a short history or the
last change. Connect the reading to a second pane and pin the history
there. Both faces observe the same running instance.

Inspect the ribbon between Tides and Almanac. Expand it to see the two
citations. Select c1 and choose **Tags**. Show the exact passage and
scope beside **verify**. Tag only c1 by default. Choosing **Whole
relationship** explicitly can also cover c2.
Preview the changed count before saving. No tag is added to Tides or
Almanac. Pin the probe in place and move the lens over the desk. The
reading may change while the probe stays still. A change in count
cannot by itself navigate the reader or mark a citation as verified.

A simpler probe can be a pure transform. For example, convert each
current reading into a tint. That version needs neither a trail nor
its own motion. Separate grants govern actions in the stateful version.

#### Editing and inspection

Select the meeting area or choose both names in **Arrange**. Show the
contributing fields, exact couplings, result rows and destinations.
Only the selected connection needs a visible wire. Pull an output to
a compatible input or use **Connect** in the keyboard list. Offer the
necessary conversion explicitly. A selection can drive multiple panes.
Disconnecting one reader leaves the source, the other readers and all
citations intact. Distinguish **Pause**, **Freeze result** and **Save to
collection**. The last two need retention or write authority.

Inspect a result to see its source paths and the most recent admitted
change. Inspect an omitted row to distinguish an outside point, a
selector miss, a missing year, an unavailable provider and a local
exclusion when those reasons may be disclosed. Preview a changed rule
without navigating, running an action or editing a page. Save the
recipe through its owner. A named layout uses P5a's draft for its
bindings. Keep separately owned tag and document edits outside layout
undo. On another device resolve sources and programs again before use.

**Done when** the five appearances above yield the stated sets and
citation counts on desktop and web. Drive the same program with a
pointer and the list. Swap the order of fields, reverse the drag, hide
one outline, pan, zoom and resize the Forme. Verify the intended changes
only. Compare a distant tray with a filter at the same location. Test
a repeated page, two citations with the same endpoints, a disallowed
source, a disconnected reader, keyboard undo, a discarded draft and a
missing provider after reopening. Preserve reading anchors, explicit
pins, page history and source facts throughout inspection.

### P5c. Navigate and inspect layers

**D131–D132, design for desktop and web.** In Coast, two exact maps
want Pilot in different columns. Date and Source appear automatically
under **Layers** on Map. A temporary mark distinguishes them in the
list. Keep focus on the current page and leave the reading tiles
alone. A second conflicting page joins the same pair. Ordinary soft
pulls still balance on one body. The [layer design](2026-12-20_simulation_layers_design.md#temporary-layers-on-map)
defines the view state and retention rules.

#### From one showing to another

1. Select Pilot. Open **Layers**. **All** overlays the admitted layers
   in this set. **Date** alone isolates that map in this pane. The
   selected page stays under the same point on screen. The surrounding
   pages take up their Date positions. An unmapped page leaves the
   camera where it was. No automatic zoom to fit.
2. Step to **Source** in the list. Inspect the new neighbors around
   Pilot. A momentary preview restores the original view on release
   or Escape. Choosing a row commits the view change locally. Selection
   can follow Pilot without changing which layer receives new pages.
3. Use **Compare** on Date and Source for adjacent views. Keep one
   highlighted page in both and independent cameras after a manual
   pan. On a narrow device switch between the same two views. Reuse
   the same accepted layer samples and chart session. Closing Compare
   restores the initiating Map view.
4. Choose **Keep** on Source. The temporary mark goes away only after
   the save succeeds. End the overlap. Date retires if no other page
   needs it. Source remains and continues to follow its rules. With
   **Freeze** instead, the captured positions stay put when a new
   publication changes the live order.

Provide the same layer list from **Arrange** and a selected page's
inspector. Separate the current interaction target, visible layers and
the destination for new work. Offer previous and next layer through
the command surface. Arrow through the layer list, preview with a held
key, accept with Enter and return with Escape. Ordinary scrolling and
page shortcuts belong to the engaged reader. On touch, tapping the
same rows and **Compare** must cover every operation. Keep the small
Map control quiet outside selection. Never draw all connections by
default.

#### Follow an influence

Select Pilot in Source and open **Influences**. Start with **Incoming**.
The breadcrumb reads **Source / Pilot**. Show one row per connection,
with its source, direction, type and state. Only the selected path
appears on Map. Here are three different reasons for what the reader
sees.

| Connection | What Inspect shows | Useful check |
| --- | --- | --- |
| Date → Source, matched pages | Pilot matched the reading at its source revision. Show the matching identities on both sides | Compare with sharing the predicate. A page unique to Source may satisfy the predicate |
| Date → Source, density | The sender, receiving body, sampled point, field and exact coupling. Distinguish requested pull, applied contribution and later motion | A pin can hold the body still while the sampled value remains nonzero |
| Source → References, citations | The outgoing assertions that qualify and the grouped reference row | Follow one tagged citation, then return to the same Pilot showing |

Choose **Trace source** on density. Reveal the sending region temporarily
even if Date was hidden, subject to admission. Highlight its contributing
pages. The reverse **Outgoing** view must locate the same connection
by ID. Follow another hop or return to the exact prior selection,
visibility and camera. Repeated visits to the same connection stop at
its recorded sample. Closing the inspector restores the initial view
without a page visit, a workspace crossing or a change to Forward.

**Preview without this connection** compares the current reading with
a candidate where that one binding is absent. Use the same admitted
inputs. Show member differences directly. A physics comparison needs
an isolated replay from the same state with the same step count. If
unavailable, show only the rule change. Label estimates and incomplete
traces. A hidden layer can still exert a force. Disconnecting it is a
distinct reviewed edit. Cancel must restore the previous view and leave
the live simulation, citations and other couplings alone.

**Done when** a pointer, keyboard and touch can each follow Pilot from
Date to Source and back, trace a hidden sender and compare its recipient.
Test missing and repeated pages, two simultaneous layer pairs, a paused
clock, a trace gap, revocation, a disappearing layer during a gesture,
Keep and Freeze across reopen, failed save and undo. Check the original
tab history, workspace cursor, reading anchors, focus, pin and number of
live presenters before and after. Use the [layer checks](2026-12-20_simulation_layers_design.md#acceptance-checks)
for identity and simulation behavior.

### P5d. Follow an influence across applications

**Design.** Open **Influences** on a result in Turnstone or another
participating app. The same inspector can cross a layer, a pane, an
application and a Mere boundary. Each step needs an explanation the
owner agrees to show. Use W3b in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-19_pane_workspace_plan.md`
for evidence, handoffs and writes.

#### From a note back to the map

Use the two Coast layers in P5c. **Browsing** and **Field research**
are separate Meres in this example. Turnstone uses Browsing and Knot
uses Field research. A wire has already been approved to send one
subject reference or none. Assume both owners also disclose the
following explanations to this viewer. The illustrative rows are
sample data.

| Stop, following inputs from the result | Evidence available at this stop |
| --- | --- |
| Knot · Field notes | **East pier** appears alongside **Soundings**. Both cite Pilot. East pier is open, Soundings is resolved |
| Field research · About | The local query accepted Pilot and included both statuses. A separate citation supplies each match |
| Turnstone → Knot | The About input consumed the Pilot reference from this specific delivery. No page text, note body or tag list traveled with it |
| Turnstone · Review pane | The pane supplied the first matching page by date. Pilot precedes Tides |
| Browsing · Source layer | Pilot and Tides each have an outgoing citation tagged **verify**. The rule reads the citation tag, independently of page tags |
| Date → Source | Date supplies the **verify** predicate. Source runs it against its own candidates. A separate current moves pages in Source |

Pick **East pier** in Knot. Follow **Inputs** to the query. One branch
explains the saved citation. The other explains the subject input.
Follow the latter back to Review. Reveal the selected Pilot occurrence
in Turnstone on demand. Choose **Uses** on the Date predicate to walk
toward the result again. The crossing appears once and keeps its
original direction throughout. On Map, **Incoming** and
**Outgoing** list connections, including ones that were idle. **Inputs**
and **Uses** narrow the walk to evidence for this sample.

The current belongs to the explanation of Pilot's position. It is
irrelevant to Review's date order. Follow the current separately from
the selected occurrence. If the pane instead reads the members of a
spatial extent, one accepted sample can explain inclusion at the
boundary. Explaining which force made the crossing possible requires
the corresponding dynamics evidence. A painted overlap alone proves
neither inclusion nor a cause.

#### Edit along the path

In **Customize**, preview changing Review's published reference from
**Oldest** to **Newest**. The reference becomes Tides, which has
**Spring range** open, **Neap range** open and **Old mark** resolved.
Separately edit Knot's Field notes filter from **All** to **Open**.
Keep all other inputs fixed for this comparison.

| Review source | Knot filter | Field notes |
| --- | --- | --- |
| Oldest | All | East pier, Soundings |
| Oldest | Open | East pier |
| Newest | All | Spring range, Neap range, Old mark |
| Newest | Open | Spring range, Neap range |

The original and combined results have the same count and entirely
different notes. Show their differences by stable row identity. Knot
may keep note names in its own window. If only counts are permitted,
never imply that equal counts mean unchanged rows. The selected
sample remains identifiable while the preview changes.

Review both proposed edits. Applying only the Knot filter leaves East
pier. If Turnstone declines the source edit, show that exact outcome.
Keep Knot's accepted filter. Offer a fresh review or Knot's own Undo.
A stale binding cannot become valid by returning to its row. If the
new selection reaches outside the approved disclosure, stop and request
the appropriate owner review separately. A new filtering rule cannot
grant access by itself.

To change the wire itself, select **Review → About** and choose
**Rebind**. Pick **Map → Selected subject**. With Pilot selected, the
same notes can appear even though the reason has changed. Show that
change of source in review. With no selection, preview the receiver's
declared empty-input behavior. Keep Review connected until both ends
accept the replacement. After acceptance, a Map selection updates
About and changing Review's order no longer does.

Pause the wire to inspect the receiver's independent state.
Disconnecting leaves both Meres and every citation intact. Editing
**verify** on the original citation is a separate source edit. Keep access
changes in the trusted permissions inspector.

**Return.** Keep the inspector route separate from the browser's
[Back menu](2026-12-30_back_menu_plan.md). Closing a temporary reveal
restores the initiating pane, camera, layer, selection and focus where
still valid. A kept view, separately opened page or saved arrangement
retains its own navigation behavior. Do not force another app to open,
move its windows, reset its selection or discard its active editor.

**Done when** reproduce the four results, allow only one owner to save,
then undo it. Test a current that moves Pilot without changing Review,
two appearances of Pilot, an owner that withholds note titles, a late
delivery, a disappearing temporary layer, a newly locked Mere and a
receiver that goes offline after submission. Compare all accessible
labels and effects before and after cancellation. Preserve every
unrelated wire, draft, citation, page visit and workspace history step.

### P6. Retire the reference application, preserve its capabilities

The replacement for the editable web workspace is the full Turnstone application (P7–P10). Passing the read-only viewer and extension checks alone cannot retire the port.
- **Built so far:** retired `ports/graphshell/src/alembic_workshop.rs`, `src/bin/graphshell_alembic.rs`, `tests/alembic_workshop_process.rs`, and their `line-ceiling.toml` exemptions (`dbaa31d9`); `web_gpu.rs` and `component.html` were already absent upstream.
- **Still owed:**
  1. **Separate harnesses from product binaries (D53).** Move `g5_peer`, `h6_transfer_peer`, `h7_sync_peer`, `c4_webrtc_host` and `n4_policy_receipt` to `graphshell/host` test or example targets. Update their callers and exercise the same protocol checks there. Keep `browsing-host-dataset` capture replay and Turnstone integration checks here. Retire `graphshell_coop`, `goal_surface_host`, `moot_resources_host`, `g1_receipt`, `g4_sessions` and `personae_vault` GUI binaries after P3/P4 parity.
  2. **Account for every product route.** For the [tree inventory](2026-09-27_graphshell_tree_migration_inventory.md#pages-and-scenario-obligations), T4 pages, extension, CLI and existing scenarios, identify the surviving command or view, its owner and a parity test. Keep fixture seeding and probe controls in test entry points. Preserve the T7 viewer and H5r installation identities.
  3. **Remove the parallel controller.** Move graph operations and views per P0–P5. Preserve browser-specific acquisition, capture, producer rebinding, export cancellation and worker handover. Retire the remaining `GraphshellApp`, editable `TreePage`, duplicate focus, navigation, forme, reading, inspection, query, projection, appearance and physics controls once their live consumers use the shared implementation. Do not retain the old app behind a compatibility flag.
- **Done when:** every inventoried workflow is accounted for, the native and browser scenarios use the shared owner, P8 migration is recoverable and P9–P10 delivery and viewer gates hold. The shipped targets work with the old product controller and GUI binaries absent. Protocol harnesses exercise the surviving interfaces.

### P7. Launch the reference browser with the shared Graphshell runner

**Build boundary (D36, D58).** Make [the root library](../src/lib.rs) independently buildable for `wasm32-unknown-unknown`. The executable and browser mount expose the same browser providers. The shared runner activates the browser state through those providers. Select desktop-only dependencies and features in [the manifest](../Cargo.toml) and host modules, not inside shared commands or views. The desktop `wasm` feature still means hosting participants. It is not the web build switch. Check the actual resolved feature paths for native networking, processes and window services, including indirect activation. Keep D33's native defaults intact.

**Same definition, same startup (D58).** Package the project as data
independently of browser code. Desktop startup, the editable web mount
and Companion supply the definition, requested entry, local settings and
available provider declarations to Graphshell W7. The branded launcher
chooses Turnstone automatically. In a general host, select the same
definition. Equivalence means the same compatible providers, grants,
inputs, settings and platform capabilities, not that any device can run
every engine. A host with fewer capabilities must still explain the
definition and its unmet requirements.

**One selected definition in both adapters.** Use Graphshell D10, W7–W8
(`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-19_pane_workspace_plan.md`)
and Mere D9–D12
(`mere/design_docs/mere_docs/implementation_strategy/2026-11-05_domain_adoption_plan.md`).
Keep the bundled `application/turnstone.toml` as
stock input and recovery material. Each host now owns a prepared
[selection](../src/application/selection.rs) rather than a process singleton. Keep
`--inspect-application` useful for a selected definition even when its
root cannot be provided. Print declared and resolved roles separately.
The branded launcher may select Turnstone; a compatible fork should
not have to call itself Turnstone to use the same providers.

- Native: select and check the definition before
  [launch](../src/launch.rs). Pass the selected instance to the
  [rail](../src/chrome_view/append_window_navigation.rs), shell defaults,
  address entry and browser commands. Read the root, tools, entry and
  defaults from that instance. Replace the fixed graph-root test with
  actual mount capability checks. A tool must have a usable contribution
  as well as a pane kind. Keep the real location and trust UI host-owned.
- Web: split module loading from profile acquisition in
  `ports/graphshell/web/turnstone.js`.
  Read the definition and explain requirements before requesting the
  writer lock or creating local state. Supply the same prepared entry to
  [the mount](../ports/graphshell/src/web_tree/product.rs) and address
  resolver. Keep platform I/O in the adapter; replace the mount's parallel
  workspace decisions with W0 components. A graph-only host can explain a
  missing tool. A host without file access can still inspect admitted
  definitions; it cannot promise checkout writes.
- Keep `turnstone.resolve` as a browser offer. Resolving an address is
  distinct from navigating or restoring a session. Give simultaneous
  requests distinct identities and use the real provider generation.
  A prepared launch consumes its explicit request once, even when the
  window rerenders or the project changes.

**Move composition out of boot.** Split [boot](../src/app/session_lifecycle/app_boot.rs)
so inspecting the application, even with a missing provider, cannot
start the browser, create a profile, fetch an address or run a mod.
Host setup makes the declarations available. The shared runner validates
the definition before activating application code. The browser then
acquires the admitted session and supplies the requested bindings. Use
the project's defaults only where the restored state has no saved choice.
Process an explicit launch request once. A definition update, a preview
or a second rendering of the window cannot replay the request.

**Browser operations (D36 as refined by D58).** Keep
`Action → update → Effect` and typed completions in
[Turnstone's reducer](../src/app/mod.rs). Expose the corresponding
operations, readings and results through Graphshell contributions.
Retain a single owner for each browser transition. Move decisions about
which operations to connect into the project and use the shared command
runtime. A missing provider cannot be replaced by a private dispatcher.

Replace the native app's parallel ownership of graph runtimes, per-pane
views, Forme arrangements and context with the corresponding components
of the one workspace. Supply Turnstone's journal and save authority to
local operations. Do not embed the imported controller, wrap it as a
second application reducer, or keep a shadow copy of the workspace.
Selection, inspection, opening and keeping remain different operations.

**Read and detach (D70–D71 and D75, identity cost check in P11).** A page still appears in a tile
and its tab is a handle (D9). Give the independently navigable child a
cheap identity. Replace the [close-and-recreate path](../src/app/pane_arms/app_tear_out_tile.rs)
with a transfer that preserves that identity, the reading anchor,
active edit and followers. Two showings of one member can be addressed
independently. A failed move leaves the source intact. Neither moving a
pane nor following a different target is itself a page visit.

**Host boundary.** Feed the same adoption logic on startup, switch, restore and reopen. Give it the profile scope, session manifests, graph and view data, settings, clock samples, ID source and admitted producer inventory. Move directory checks, storage leases, key access, window handles, network clients, executors, guest runtimes and device creation to their hosts. Use opaque file or resource bindings rather than pretending a browser file has a native path. A requested effect names the resource and operation, not an OS API.

Extend [the existing effects](../src/action/effect.rs), not a second RPC framework. Correlate work by the owning session, graph and runtime incarnation, plus request, target and revision or grant generation where applicable. Revalidate at dispatch and completion. Supersede or cancel work when the showing is rebound; discard late results without modifying the replacement. Distinguish refusal, failure, cancellation and success. Drain or join work before releasing resources it can touch.

**Presentation (D72, D76).** Use the same Graphshell workspace components and Turnstone contributions for both hosts. Bind Cambium focus and IME to the active presentation. Preserve product chrome, settings, dialogs, reading and authoring behavior. Extract the geometry and stacking rules from [the surface plan](../src/shell/shell_surface_plan.rs) so paint, hit testing, focus and accessibility consume the same placement and revision. Translate window events or web events at the boundary. A detached native lens and a constrained web presentation can differ in placement without changing the pane's identity or writing OS geometry into shared graph truth.

**Done when:** the root `turnstone` library checks for both native and browser Wasm targets. The branded native launcher, production Wasm mount and Companion open the same authored project via W7. Compare with an equivalent general host using the checks below. An invalid definition cannot fall through to hardcoded product assembly. Exercise a session switch during fetch, a late save after graph replacement, a stale grant and a document rebind. Replay the same inputs with supplied times and IDs; compare the observable actions, state and deltas. Changing hosts must not introduce a second product dispatcher, pane registry, navigation model or layout implementation.

### P8. Portable sessions, custody and migration

**Application revision versus session (W8).** Keep the shipped revision,
a project draft, personal overrides and a session save separately
identifiable. Restore state against compatible definition keys. Preserve
old IDs and edits across updates. Show an orphaned binding as repairable
rather than rebinding by title or deleting it. Incompatible revisions
must leave a recoverable project and session. Keep profile identity,
permissions, visits and private bindings out of an application export.

**Workspace portion (W6, D73–D75).** Include the workspace in the existing save.
Map saved Turnstone numeric pane IDs, references, stations and member-only
tiles together within each store. Preserve distinct appearances; never
identify them by URL, title or a bare member key. Validate identities
before activation and persist the mapping consistently across reopen.
Convert old resident, invited and frozen kinds into source bindings with
their original disclosure limits. A saved kind, layout or route cannot
restore a live grant. Preserve unavailable sources for explicit recovery.

Use Pandect's manifests and session primitives with Muniment's storage suppliers where applicable. One logical save contract covers graph identity and deltas, document and facet revisions, kept content references, chronology, workspace and per-pane view state, preferences and the current-session marker. Keep host-local credentials, handles and transient bindings out of exported state. Separate a saved file, a kept version, a synchronized copy and a recovery pin. Each has its own observable completion.

- Native storage may retain its filesystem layout. Browser storage uses IndexedDB, with transaction completion before acknowledgement. Request persistent storage where supported, show actual status, expose export and recovery, and handle quota refusal and eviction. The offline application cache is disposable, never the graph store.
- Replace fixture startup with a real browser-local provenance scope using the [existing local profile model](../ports/graphshell/src/local_profile.rs). A local scope is not a persona or grant. Keep fixtures and their databases out of normal startup. Browser code receives scoped evidence and results, never Djinn's seed, private keys, vault root or an unrestricted signer.
- Reuse [Companion's writer and follower protocol](../ports/graphshell/web/extension/README.md). Fence writers by store and generation. A follower forwards identified edits and sees only committed acknowledgements. Deduplicate retries across writer loss, reject stale leases and resume after suspension without relying on unload. For a paired session, carry the same edit and acknowledgement semantics over an explicitly authorized cross-origin route. Same-origin tab coordination does not bridge these stores.
- **Pairing (D38).** Bind the pairing to both endpoints, the owning store, session and granted operations. Either host can serve its own session while following another. The owner validates the binding, revision and writer generation on each edit. Losing the route does not promote the follower to writer of a second copy. Show pending work separately from a committed edit. Reconnect by request identity; on revocation reject further edits and stop serving the projection. Keep unpaired sessions usable. Apply [profile scope D20](2026-11-02_user_agent_taxonomy_plan.md): site data, cookies, trust exceptions and hardware grants stay local. Pairing alone opts into neither personal preference sync nor capture.
- Recognize desktop sessions and sidecars, the installed extension store, earlier single-slot saves and edited reference stores. Distinguish reference data from real work without discarding ambiguous edits. Validate schema, identities, references, grants and content availability before activating a migrated session. Keep the original recoverable through interruption and verify reopen before switching. A missing or corrupt store must not be overwritten with sample data.
- Apply the [host plan's transfer rules](2026-10-28_graphshell_host_plan.md): same-persona replication preserves IDs, cross-scope copy records descent, retirement needs separate authority. Use versioned internal framing and strict trust-boundary decoding. A link or imported manifest cannot restore an expired grant or silently broaden disclosure.

**Done when:** cold reopen and round trips in both directions preserve graph, selection, history, kept versions and layout within their scopes. Pair in both directions with a different local session open in each host. Test competing views, writer crash mid-edit, retries, interrupted migration, quota refusal, offline recovery, an expired pairing and a malformed record. Reject a request for a different session and a replay after unpairing. Rejected imports leave the destination unchanged; recoverable user work survives a failed upgrade.

### P9. A web-native application, Companion and site embeds

**Delivery.** The T7 viewer remains independent of the runner and authoring tools. Replace the editable [web mount](../ports/graphshell/web/loader.js) with the shared application's Cambium web host. Load it directly by URL, as an installable web app and from extension-packaged assets. Keep JavaScript for browser API bindings, startup and lifecycle, not workspace behavior. Version and cache the application definition, dependency declarations, app shell, Wasm, glue and workers together. Roll back a mismatched update as a unit. An interrupted update must leave a coherent offline version; coordinate an upgrade with dirty sessions and old tabs.

**Renderer delivery (D40).** Use the same full-app Wasm artifact for both presenters. Select the backend at runtime; when WebGPU cannot initialize, automatically use WebGL2 where available. Exercise an offline relaunch without WebGPU and recovery after device loss. Verify the actual backend and a rendered frame, retained selection and unsaved edits, with no second renderer fetch. If neither backend works, report the reason. Keep worker payloads separately identifiable in the delivery measurements.

**Navigation.** Resolve deep links to the graph, workspace, resource, saved scene or invitation through ordinary admission. Preserve selection when opening a full workspace from an embed. Reflect committed navigations in browser history. Replaying Back/Forward must not push another entry, duplicate an access or repeat a write. Keep drafts, private queries and durable credentials out of URLs. Provide reachable equivalents for commands the browser reserves.

**Linked tabs (D37).** For sites outside both read and embed access, label the destination and let the person choose an available route. A linked tile focuses the real tab. Bind its live handle to the tile, browser connection and binding generation; store the page reference, not a reusable tab number. Match navigation updates to that binding. Opening an external page alone grants no subsequent observation. In-place viewing requires a separately admitted engine.

**Interaction.** Support pointer, touch, keyboard, composition, clipboard, picker, drop, download, safe areas, virtual keyboards, zoom and viewport changes. Keep the D34 row, active edit and trust warning usable at 320 and 420 logical pixels. Map retained semantics to accessible host controls with stable focus, roles, names, actions and live updates. A canvas screenshot does not establish accessibility.

**Packaging.** Preserve existing extension IDs and `org.mere.graphshell`. Keep permission checks in the privileged adapter; validate the requesting context and advertised operation. Consent to remember visits, read page text, control tabs and use native messaging are distinct. Revocation stops future access and invalidates queued work under that grant. Keep the viewer read-only with its WebGL2 route and separate T7 limits. Count the physics worker at canvas startup, not at first drag (D54). Do not link the application into an embed for convenience.

**Done when:** fresh and returning users can open, install where supported, work offline, relaunch and upgrade. Test real deep links, history, touch editing, composition, assistive navigation, file round trips, interrupted updates and denial of optional permissions. The same cached full-app build passes the D40 renderer checks. T4's live routes and scenarios run on the surviving compositions. H5r verifies installed-profile upgrade, capture, refusal and native messaging. T7's viewer Wasm remains at most 3.50 MiB gzip with its independent page and glue limits.

### P10. Browsing and services through one producer inventory

**Clip intake (D69).** [Saved passage](../src/saved_sources.rs) and live engines produce `DocumentClip`. [Research notes](../src/shell/research_notes.rs) currently tie their offer to a Knot target. [NativeClip](../src/retained_clip.rs) and the [owner queue](../src/retained_clip/owner_ops.rs) currently accept Knot and Redshank exports. Neither the underlying `knot-document` library nor a default mod should be required to keep a selection.

- Bind the selection to its source, revision, pane and admission independently of the destination. Preserve the distinction between a source response and an observed representation. A lost DOM range can become a supported quote only with explicit evidence of that change. Do not fetch again.
- Add document intake to the existing bounded owner. Map the selected material to Gather’s `retain_clip` with `PortableClipV1`, anchors, selected parts and private backing. Count both against the existing queue and storage limits. Resolve the new manifest through the retained reader before publishing a graph reference and source relation. Reuse `retained_clip::address`. The unused `write_clip_node` stores a second body; retire it once references cover its useful title, preview and relation behavior. A refused or stale write cannot publish a phantom node.
- Pass the same admitted selection to the [Knot adapter](../src/knot_authoring/knot_clip_handle_same_admission.rs) only for Insert. Verify Keep with authoring disabled, Insert with an available endpoint and zero new retained records, both actions with one retained record, and a missing endpoint with Keep still working. Test source revision and custody changes, replay, reload, and export with private backing withheld.


Graphshell resolves offers, attachments and lifetime. Turnstone selects the eligible supplier under the current user-agent policy, mediates consent and defines the effects. No host-local inventory overrides the product selection rules.

**Contributions and outcomes.** Account for every operation referenced
by the project against the real producer inventory. Reuse the existing
[mod projects](../src/mod_projects.rs), [Lua command packs](../src/command_packs.rs),
runtime pane registrations and endpoint sessions. Use the target's actual
support; bundling the web app does not make every desktop guest executable
in a browser. For workflows, publish typed inputs, outcomes, effect class,
owner, revision and availability. Bridge deferred [effects](../src/action/effect.rs)
to correlated completions. Keep host checks, principal and disclosure
intact at each hop, including a prompt followed by a focus change.

Apply [engine adoption D1](2026-08-03_turnstone_engine_adoption_plan.md) and [host D3](2026-10-28_graphshell_host_plan.md). Distinguish acquisition, rendering, interaction and retention. An offer identifies supplier, supported operation and formats, transport, grant scope, lifetime owner and availability. Resolve against the current target at use time. Surface the actual supplier, access restrictions and fallback, including when a producer disappears. Opening a link is not proof that Turnstone received the page bytes.

| Operation | Shared product responsibility | Host or attached producer |
| --- | --- | --- |
| Read and navigate | One tile lifecycle, navigation, find, selection, media, download, capture, citations and restoration. | Genet and Pelt for admitted bytes and retained resources; allowed embeds or host navigation for live sites. Native engines remain selectable where present. A remote session presenting a live engine is distinct from a peer returning document bytes. |
| Protocols and peers | Route by capability and content, preserving trust prompts, redirects and address provenance. | Browser fetch under origin policy; browser WebRTC sessions; native or explicitly granted producers for restricted retrieval, Gemini, Gopher, Finger, radio, anonymous routing and other non-browser transports. A renderer accepting Gemtext or Micron does not establish transport support. |
| Local, resident, invited and shared work | One inspection, query, graph, editing, history and sharing experience. Mutations go to the owner at the observed revision. | Local graph operations or authorized Graphshell sessions. Preserve source scope, live versus frozen state and the owner's failure or refusal. |
| Research, inference and pooled resources | Show selected sources, provenance, eligible resources, cost or limits when offered, progress and cancellation. | Use available local or granted suppliers. Distinguish model hosting, query access, storage and compute grants. A graph invitation alone authorizes none of these. |
| Contributors and automation | One command catalog for UI, accessibility, scenarios and admitted agents. Preserve typed mod manifests, guest blocks, applets, practice and workshop surfaces. | Use compatible browser workers or native runtimes behind declared capabilities. Keep D33 desktop defaults. Deny unavailable effects explicitly; respect the existing separation of AI-facing and radio management routes. |

**Linked-tab checks (D37).** Open two tabs at the same address. Focusing or navigating one changes only its bound tile and records a committed navigation once. Close, replace or revoke it, then deliver a late event. Show the disconnected state, keep the graph record and reject the stale event. A restored tile must not attach by URL alone. Verify external opening without Companion, a blocked open, a linked tab with page-text access denied and a separately selected attached engine that actually displays the page in place.

**Done when:** the same command can select a permitted supplier, report its loss and recover after reattachment without opening another workspace. Test a readable response, frame-only page, site denying both access paths, retained offline document, authorized peer and disconnected or revoked supplier. Do not silently forward blocked requests, data or credentials to another party. Verify the actual data or frames delivered and the resulting graph and history, not just the producer's listing.

### P11. Performance, measured on the shared application

Include definition load, validation, provider activation and first usable workspace in the editable application measurements. Report their costs separately from T7's site viewer. Verify the two host paths are using the same revision and comparable capabilities.

Keep one device per host composition where supported. Pass compatible handles to Cambium, Genet, graph rendering and compute. Mark CPU copies and readbacks explicitly. Keep full-app WebGPU and WebGL2 routes distinct in measurements. On resize, device loss or backend replacement, rebuild transient resources from retained state and retire old work before releasing its handles.

**Price the identity, not a running page (Graphshell pane-workspace D2).**
Repeat W1 with fixed visible work and increasing inactive Workbench
children on native and web. Compare an unchanged workload against the
current compact [member list](../src/workbench_tiling.rs). Report the
incremental bytes per child including indexes and saved state, restore
cost, focus latency and records touched. Count [retained renderers](../src/shell/renderers.rs),
[content admissions](../src/shell/content_pool.rs), surfaces, subscriptions,
GPU resources and idle wakeups independently. Hold background policy
constant and account for ongoing media, downloads and unsaved edits
separately. Verify that dormant identity alone activates none of those
resources and adds no per-frame traversal. Include a forced eager
allocation as a failing control. D2 remains conditional until both the
structural checks and the measured P11 budgets pass.

**Editable web physics (D41).** Reuse the [physics worker transport](../ports/graphshell/src/web_physics_worker.rs) for CPU work and extend it for [projection previews](../ports/graphshell/src/projection_dynamics_compare.rs). Keep GPU repulsion on the shared renderer device. Distinguish a live graph from a preview slot and correlate results with the current graph incarnation, input revision and execution generation. Superseded results cannot move the live canvas. A preview cannot write through to the source graph.

On worker startup failure or loss, invalidate its outstanding results before resuming from the last accepted state. Report the active execution mode. Limit inline work per turn and yield to input. Test forced startup failure, loss during a drag, a late preview after a recipe change and recovery without duplicate steps. Compare the accepted state for identical inputs across worker and inline CPU routes. This fallback belongs to the full app; the engine-free viewer keeps its existing failure behavior.

- **Idle and input.** Wake on input, visible changes, due timers or completions. A settled app with nothing due generates zero application wakeups. Do not count browser housekeeping as application work. A hidden view must be able to acknowledge a storage completion without driving continuous paint.
- **Work proportional to change.** Apply graph deltas to indexes and projections. Compare a folded delta stream with a rebuild from authoritative tables. Cache layout and semantic geometry by relevant revisions, virtualize large grids and retain unchanged document surfaces. Instrument dirty sets, actual repaint, repeated walks, bytes and rows by kind.
- **Bounded background work.** Use the existing worker and task seams for expensive physics, indexing, parsing and decoding. Bound queues and in-flight bytes, coalesce superseded view work and retain durable edits. Support hosts without shared memory. Keep single-threaded operation responsive by yielding bounded work. Load optional producers, dictionaries, models and expensive engines on demand; account for their first use.
- **Comparable workloads.** Extend [FrameTimings](../src/frame_timing.rs) and [retained projection checks](2026-10-30_retained_projection_plan.md). Measure cold and warm first pixel and first usable input, compressed initial bytes including both presenters, deferred bytes by producer and worker, input-to-present and frame submission p50/p99, idle and peak memory, queue saturation, dirty tiles and idle wakes. Include a large graph, live reading alongside Arrange, scrolling, an active edit, background sync, suspension and device recovery. Record host, backend, display rate, workload and build profile with each comparison.

#### Delivery budgets (D54)

The [T7 gate](2026-10-28_graphshell_host_plan.md#t7-viewer-delivery-and-live-site-cutover) limits individual files. It does not predict the wait to use the graph. Keep those checks while measuring these distinct paths:

| Path | What to count | End of the wait |
| --- | --- | --- |
| Site article before activation | HTML, styles, images, fonts, scripts and any speculative downloads. Keep the existing 64 KiB first-load check separate. | Readable main content. Proposed field targets at p75 for mobile and desktop separately: [LCP ≤ 2.5 s, INP ≤ 200 ms, CLS ≤ 0.1](https://web.dev/articles/vitals). |
| Embedded viewer | From activation, count both loader scripts, dataset, glue, WebGL2 Wasm and any other resources through first use. Record the worker script, glue and physics Wasm as part of activation traffic even when they finish later. | First correct graph and first input with a visible response. Record physics readiness separately. |
| Editable app and Companion | Include both D40 renderers, workspace, initial source, persistence and startup workers. Report deferred tools on first use. | First usable workspace, then a successful edit and durable reopen. |
| Return and offline | Separate a warm cache, a changed dataset, a version upgrade, a cold profile and offline recovery. | Same interaction as the corresponding cold run, with actual transferred bytes and cache state. |

**Derivation.** Measure typical and constrained connections on named devices. Compare optimized release builds, compressed as served. Use [encoded body size](https://developer.mozilla.org/en-US/docs/Web/API/PerformanceResourceTiming/encodedBodySize), [transfer size](https://developer.mozilla.org/en-US/docs/Web/API/PerformanceResourceTiming/transferSize), worker requests and server logs. Distinguish a cache hit from missing timing permission. Record response latency, bytes, compile, initialization, decode and paint on the same timeline. Count overlapping download and compilation only once.

For a given connection, the upper bound in bytes is `goodput_Mbps × 125 × (target_ms − nonoverlapping_ms)`. If the remainder is negative, shrinking the file alone cannot meet the target. At 10 Mbit/s the existing 3.50 MiB Wasm ceiling alone allows 2.94 s on the wire. Validate the calculated ceiling against actual interactions rather than summing percentile estimates.

**Provisional engineering target (D57).** Keep the reading page independent of viewer downloads. Target 3 s cold at 10 Mbit/s and 0.5 s on a cache hit from explicit activation to first presentation. Retain 5 and 25 Mbit/s comparison runs. Report the first responsive interaction and worker readiness separately. In the [local calibration](archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md#2026-12-19-viewer-delivery-calibration), allowing 680 ms outside critical body transfer leaves about 2.90 MB (decimal) at 10 Mbit/s, or 1.45 MB at 5 Mbit/s for the same wait. The 2.90 MB estimate covers all critical compressed responses together, including both loaders, dataset, glue and Wasm. It is neither a per-file allowance nor a cap on total traffic. Measure the first successful interaction and mobile field distribution before adopting a limit. Preserve a functional reading page on slower links even when activation takes longer.

**Serving cost.** Multiply observed bytes per visit, activation, return and update by the corresponding request counts. Distinguish bytes delivered to visitors from origin traffic after edge-cache hits and revalidation. Report cold egress per 1,000 activations, peak demand, cache lifetime and incremental cost per release. A cacheable script and a freshly fetched dataset have different costs.

**Acceptance.** Publish the workload, distribution of waits, cold and warm transferred bytes, origin cost and margin behind each proposed limit. Exercise an eager viewer download on a page meant to defer it, an uncached repeat and a slow interaction with a small payload as failing controls. Keep T7 enforced until its replacement is agreed. Do not use viewer size as a proxy for the full app.

**P11 done when:** the D41 execution, recovery and W1 identity cost checks pass and optimized builds meet agreed, named workload budgets on the supported hosts. Establish those budgets from reproducible baselines, not the debug Wasm size or viewer cap. Use configurable units-last limits. Verify quiescence, pixel markers, delta/rebuild parity and fresh semantics. A planted idle timer, stale surface or full repaint of unchanged tiles must fail the relevant check. Keep workload records locally, including failures.

### P12. Readable code and durable convergence checks

**The Turnstone project in its own browser (P7, Graphshell D10).**
Open the named application project at `application/turnstone.toml`.
Distinguish its declared sources and dependencies from the repository
that also contains Rust providers, tests and ports. Inspect can follow
a role to its owner without making all provider sources part of the
application's private draft.

| Action | Observable result |
| --- | --- |
| Inspect this control | Show installed, linked or preview context, exact source and active revision, effective override, provider and binding status. Do not execute the command. |
| Customize | Edit the personal layer. Show when it masks a project change. Clearing it reveals the current parent. |
| Open project | Edit the owning TOML and assets with W8. Include authored additions, changes from other editors and deletions in declared scope. Show repository status separately. |
| Link development session | Show candidate changes next to the running revision. Apply explicitly or enable validated reload for this session. An invalid candidate leaves the browser usable. |
| Recover draft | Compare the private revision to its base and local files. Recover explicitly through the project owner, with changes visible to the linked session like other edits. |
| Install revision | Select and activate a reviewed revision through W7. Keep the last working installation recoverable. |

Reuse the [mod project diff](../src/mod_projects/authoring.rs) for text
review where appropriate. Its file list and line normalization cannot
establish source membership, exact byte identity or the base for
recovery. Use the shared adapter for those. Preserve the separate mod
build and rollback path.

**Joint project check (P7, P12, W7, W8, Mere D9–D12).** Use the real
Turnstone project with unchanged executables. Inspect the Memory rail
item (`turnstone.trail`), trace its position to `workspaces.main.tools`
and its renderer to the provider. Move it in a personal override, clear
the override, then move it in the project. Review the source diff and
open the changed definition in equivalent branded and general hosts. Keep the existing saved pane
and view keys. A separate host pinned to stock must
stay unchanged. Require equivalent results with equivalent offers;
the graph-only inventory must identify unavailable tools by name.

Recover an uncommitted project change on a paired device into a different
checkout. Change the same file externally during review and require a
fresh comparison. A successful recovery changes the selected source,
not the installed app. Break a required role and inspect the reason
without creating a profile or repeating the last address request.
Use D60's shared interaction checks and Turnstone's actual completions.
These checks complement the multi-step workflow and release gates below.

**Application source and authoring (D58).** Make the shipped project a
normal input to packaging and review. Validate its references against
each target, record the included revision, and trace product decisions
to source definitions or protected owner code. Inspect an installed
control in place. Customize it without writing to the project. Explicitly
open the writable Turnstone project or fork it, edit the same control
and a workflow visually, inspect the TOML change, rebuild the definition
and open it in a fresh compatible host. A stale editor must surface a
conflict. Keep the original release and user data recoverable. Document
these paths alongside install, recovery and permission controls.

Apply `mere/design_docs/doctrine.md` (stack 1, 3 and 6–9) and `mere/design_docs/2026-12-08_code_hallmarks_brief.md`.

**Scope (D43).** Review the shared application, native and browser hosts, Companion and retained port code, including features with no duplicate implementation. Trace each responsibility through its state, commands, effects, views and tests. Use the review questions below even where a module already passes the line ceiling. Keep coherent modules in place. When regrouping, check the same public entry points and behavior before and after the move.

| Review question | Required change and evidence |
| --- | --- |
| Open the same stock project in the branded build and an equivalent general host. | Compare entry, resolved roles, commands, state transitions and results. Remove the definition: both must report it missing instead of launching a hardcoded browser. Remove a required provider: inspection still works and the affected entry explains the failure. |
| Change a real workflow in Graphshell, keeping both executables unchanged. | Route the kept-version evidence view to a different pane and change how an unavailable result is presented. Both hosts follow the new definition. Force a delayed open, revoke access and deliver an obsolete completion. Neither opens the wrong version or records duplicate visits. |
| Customize, upgrade, fork and reopen. | Confirm a personal edit survives a compatible update, reset reveals the revised base, and a distributable fork does not carry profile data or grants. A broken project cannot hide trust UI or prevent recovery. |
| Can a reader follow one operation? | Group a responsibility's types, invariants and related methods in a named module. For example, place the two IME caret calculations together; separate capture consent, normalization and durable intake in the oversized port. Prefer explicit boundary imports. Retire mechanical path indirection, duplicated wrappers and obsolete milestone commentary. Keep explanations of ownership, invalidation, refusal and recovery. |
| Does each decision have one owner? | Trace action, admission, state transition, effects and projection. Retain the complementary behavior and tests of each predecessor. Use, configure, compose or extend existing dependencies before adding an abstraction. A component is normally a module. A new crate must name the consumer or build boundary it serves. |
| Does the source obey house style? | Enforce the 600 physical line limit across owned code, tests, scripts and shaders with `house line-ceiling`. Split along existing responsibilities without widening visibility. Remove exceptions as their files shrink or retire; reject stale exceptions and track remaining debt by reason. Avoid arbitrary minimum lengths, directory quotas and blanket lint suppression. |
| Can the portable layer accidentally become native again? | Keep native dependencies and ambient clocks, filesystem, environment, sockets and unbounded channels outside portable state transitions. Check the resolved feature paths, including transitive ones. Detect mismatched shared dependency revisions across build roots. Preserve the target-specific Wasm flags and verify the actual production mount, worker, extension and viewer profiles. |
| Are shared rules applied everywhere? | Cover root and nested manifests and member lint inheritance. Apply the family visibility, documentation, unsafe-operation and zero-stub lints, with warnings ratcheted as debt clears. Check canonical formatting, Clippy, decisions, hooks, patches, convergence and source limits locally. Use generated house hooks. Keep a mechanical formatting sweep separate from semantic edits per [rustfmt policy](../rustfmt.toml). |
| Can the checks detect regressions? | Extend [the boundary runner](../scripts/check_boundaries.py) beyond its native matrix. Include real browser-target compilation, package and dependency checks, plus negative controls for a native dependency leak, an oversized owned file, a stale exception, corrupt payload and a rejected grant. Review cohesion and duplicate behavior by reading code; formatting and file counts cannot establish them. |

**Qualification matrix (D39).** Record the actual platform, browser or engine, delivery mode, capabilities and backend for each result. Do not count a viewer, mocked device or build-only check as a full application run.

| Delivery | Required coverage | Distinguishing checks |
| --- | --- | --- |
| Native | Windows, macOS, Linux | Launch the root product, navigate, detach and restore panes, verify native service and engine selection. |
| Desktop web | Full application in desktop browsers | Exercise the browser mount, storage, Back/Forward, offline relaunch and installation where available, including a session without Companion. |
| Mobile web | Include Safari on iOS and Chrome on Android | Exercise real touch, composition, virtual keyboard, viewport changes, background suspension and restart. A narrow desktop window is not mobile evidence. |
| Companion | Chromium and Firefox | Exercise packaged startup and upgrade, independent use, scoped pairing, linked tabs, separate capture grants, revocation and loss of the native bridge. |

**Cross-host acceptance.** Drive one behavioral scenario set through the shared actions and real host input. Cover boot, address and link navigation, history, workspace edits, graph and pane focus, reading, authoring, guest blocks, saved sources, collaboration, settings, import/export, cancellation, restart and recovery. Compare canonical data, identities, retained selections and availability for the same capabilities. Test refusals separately where capabilities differ. Keep native, browser, extension, physical device and replay results distinct. Use headed interaction and accessibility checks for the visible paths. Update the user guide with launch, offline storage, pairing, permission withdrawal, recovery and host differences.

**Done when:** D58 passes the [cross-owner checks](#cross-owner-acceptance), the D43 review covers the entire application, including non-overlapping features, the shared scenarios pass across the D39 matrix, both application trees have converged on one maintained product implementation, the imported source-size debt is resolved by consolidation or retirement, surviving packages pass the shared local checks, and deliberate violations fail. A contribution to portable behavior changes one implementation and its shared scenarios. A host-specific contribution changes the relevant adapter without forking product policy.

### Cross-owner acceptance

Run the following on the actual application as part of P7–P12. Pair the
library checks with the product effects they cannot establish. A missing
capability must be distinguishable from a missing implementation.

| Exercise | Required browser result |
| --- | --- |
| View one resource in Read, Map and Roster, then change a projection, its tier rules and a context link. | Preserve the resource, local reading anchor and independent views. Only explicit links coordinate them. Reprojection does not fetch, Keep, create a visit or assert a relationship. Opening a link uses the intended tile and records the accepted visit once. |
| Show the same address twice. Move the active reading between a Workbench and a lens, then restore on a narrower host. | Keep the intended producer or report that reattachment is unavailable. Preserve the draft, focus and correct Inspector target. A late event for the other showing cannot replace the reading or reuse its permission. Repeat with a rejected drop. |
| Follow a resident or invited record, change focus with a form open, then revoke the offer. | Inspect, Arrange and Memory identify the source; stale submission and late completion cannot affect the replacement. The user's local session and its grants are unchanged. |
| Upgrade a desktop workspace and an edited web store, reopen offline, then reconnect. | Migrate old pane tags, identities, readings and saved versions without guessing live handles. A broken mapping leaves the original recoverable. Reattach available producers through fresh admission. Verify the T7 viewer still omits the editable application. |

The native and browser routes must exercise the shared owner. Keep
platform-specific evidence separate where D39 requires it. Preserve the
[host plan](2026-10-28_graphshell_host_plan.md) checks for N1/N2, T4,
H5r and T7.

## Remaining qualification

**Implementation handoff, 2026-12-21.** Keep the single application boundary in D58. Graphshell W1 now supplies `platen::panes::PaneWorkspace`. W7–W8 still own general workflow activation, editing and revision binding. D70–D76 require independent document showings, detached presentation with writer takeover, reversible projection using pane minimums, explicit shared editing and common layout limits. The outer pane record alone does not implement those behaviors. See [verification](#progress) and the [cross-window checks](../ports/graphshell/web/tests/README.md#turnstone-workbench). The [shared editor](../src/panes/named.rs) captures the primary workspace and open reading views as one named arrangement. Restoring checks both levels before changing either. The [web Forme adapter](../ports/graphshell/src/web_tree/forme/named.rs) and [desktop session adapter](../src/panes/named/native.rs) keep private state local. The [sizing editor](../src/panes/minimums.rs) uses a separate record per application workspace within the local profile. The compass follows the focused showing and retains the doubled scope arrow. D86, D89 and D92 govern live engine sessions and their site profiles. The six native providers use Cambium’s retained runner. A browser opening the stock project does not mean all six providers are present there. The Memory label retains `turnstone.trail`; the outline engine and full lifecycle still need Memory and Overview consumers. Preserve the save and inspection gates in D62 before retiring the old store and cards. D60 still needs the shared event checker. D61, D65–D68 and D69 define behavior, not shipped layers or standalone document clip intake. Use their isolation, round-trip, disclosure and insertion checks above and in the linked design. The distribution of the Knot editor is independent of the clip decision.

D55–D57 resolve the pane, follow defaults and provisional viewer target. P3 still needs owner-by-owner checks of lifecycle operations and live search coverage. P11 still needs mobile and desktop field distributions, serving costs, the editable app's own workload budgets and a decision on any replacement for the T7 gates. D58 still needs the shipped project, common runner, in-app authoring and equivalence checks. Existing native or web receipts do not establish these.

## Findings

- 2026-12-31, P5d. [Source binding](../ports/graphshell/src/web_tree/source_binding.rs)
  distinguishes owner, Forme, map selection, reading and inspector
  rule. The [connection surface](../ports/graphshell/src/web_tree/connection.rs)
  highlights a graph route. [Link inspection](../ports/graphshell/src/web_tree/link_inspection.rs)
  checks the source of an assertion. These can anchor the trail.
  They do not certify consumption of a value in a separate app.
- 2026-12-31, P5c. The [dynamics summary](../ports/graphshell/src/web_tree/dynamics_inspection/explanation.rs)
  distinguishes configured constraints from observations. The
  [coupling editor](../ports/graphshell/src/web_tree/coupling.rs)
  previews an authored strength without simulating a force. The
  [compass menu](../ports/graphshell/src/web_tree/scope_navigation/history_menu.rs)
  uses reading trails and arrangement crossings. A pane-local layer
  return path and isolated effect comparison still need implementation.
- 2026-12-31, P5b. The [field inspector](../ports/graphshell/src/field_inspection.rs)
  delegates to Graphshell and adds a distinct Forme read with the
  workspace editor enabled. [Tests](../ports/graphshell/src/field_inspection/tests.rs)
  distinguish selector membership from a bounds hit, check two
  overlapping fields in deterministic order and keep Forme and Numen
  owners separate. [Local edits](../ports/graphshell/src/local_edit.rs)
  preserve separate statement handles for tag and non-tag assertions.
  These paths do not yet implement composed outputs or link tag editing.
- 2026-12-31, P5a. The [browser Forme adapter](../ports/graphshell/src/web_tree/forme.rs)
  already translates tile events, canvas drops, cancel and draft history.
  Its pointer path begins at a graph node. Its [canvas region](../ports/graphshell/src/forme_workspace.rs)
  uses the document projection, while a split preview can use view
  geometry. [Repeated view tests](../ports/graphshell/src/forme_workspace/views_tests.rs)
  preserve independent passages. A graph key alone cannot identify the
  intended showing. [Live document accessibility](../src/a11y/project_live_document.rs)
  already consumes outline facts. These are candidate inputs for a
  heading index, without assuming a complete capture or a live renderer.
  The bidirectional editing overlay and input transfer remain unverified.

- 2026-12-29: D124. The [base role](../src/panes/activity.rs) belongs to a tiled stack. The selected tab supplies the rail indication. A second showing of the same kind can be visible and have the keys without claiming the rail. Match explicit placements by station, since Inspect and Memory can now be stage panes as well as drawer tabs.
- 2026-12-22: D96–D97. Windows used one action for the rail and the reveal command. On the web, switching from Read to Map went through scope navigation, which could restore a camera or fit the graph. In the Windows replay, Roster used the followed reader’s published member as the highlight even when the Map selection differed.
- 2026-12-22: D93–D95. The [desktop reader](../src/content/live_views.rs) distinguishes the original member from the live document. The [web workbench](../ports/graphshell/src/web_tree/forme/views.rs) distinguishes a showing from its document. Both Map and Roster need that document, not the showing ID or selected member. Cartography exposes the folded and filtered scope separately from the projected node bounds.
- 2026-12-22: Genet lists `outline` as unimplemented (`genet/components/livery/properties.toml`), so the highlight on toolbar menu rows was never drawn. It is now an inset shadow, which Genet paints ([chrome_sheet.rs](../src/ui/chrome_sheet.rs)). The `:focus-visible` outlines in Cambium's `shell.css` and Turnstone's sheets remain invisible; implementing `outline` in Genet would show them all.
- 2026-12-22: `RetainedSubtreeLayout::ensure` drops every element's scroll offset when it lays out again, so any DOM change, a moved highlight included, returned a scrolled menu to its top. [Menu focus](../src/chrome_view/menu_focus.rs) carries the offset across a sync and reveals the highlighted control. An element's scroll range now includes its bottom padding and border; without them the last row stayed partly under the border.
- 2026-12-22: `Canvas::follow_link` clears a selection of links on Map, and Turnstone found no public Canvas call that restores one. Keeping a link therefore preserves a selection of nodes but not one of links. The repair belongs in Graphshell.
- 2026-12-22: the link rows of the pointer palette still filter the catalogue behind them by label ([context_palette.rs](../src/app/palette/context_palette.rs)), so a pack command labelled exactly like one of those rows is hidden there. `Ctrl+K` lists it.
- 2026-12-21: [The second Cambium viewport](../ports/graphshell/src/web_tree/detach.rs) leases the running application, with its own document, layout, events and canvas. The owner sends the second surface to its child rather than enlarging the first. In the first Chrome run a retained producer supplied a foreign node to the child accessibility pass. The result was a black pane even though the storage channel said Connected. Cambium `3781ce80` restricts producer labels to nodes belonging to the current window.
- 2026-12-21: [Sizing](../src/panes/minimums.rs) layers positive logical sizes over the project without changing its authored data. `load_pane_minimums` takes the host's separate saved preferences. `set_pane_minimum` applies only after the host's write succeeds. Unreadable input must be preserved. When a user resets a kind, use the latest authored minimum or the pane declaration. Both stock hosts look up overrides in the local profile by project and workspace.
- 2026-12-21: D84–D92. The [pane record](../src/panes/record.rs) includes descriptors and view states, and Platen retains identities after closing a tile. A named capture excludes both private pane records and closed tile bindings. The ordinary personal loader prunes absent members, so the named loader checks the graph and tool inventory before invoking it. The [scope controls](../src/scope_navigation/presentation.rs) distinguish navigation inside a reader from crossing the wider trail.

- 2026-12-21: One page can occupy multiple tiles. A graph lookup, inspector source, offered link or canvas pin needs the document ID. Selection of a tab, its anchor, appearance, history and restored focus need the showing ID. Platen's identity map keeps the original UUID for old, single-view saves. The [native reader](../src/reading_view/views.rs) and [web reader](../ports/graphshell/src/web_tree/forme/views.rs) translate at that boundary.
- 2026-12-21: The former JSON shape can exceed the parser recursion guard before 32 split levels, because each level nests several containers. Platen retains the shallow encoding and can store deep layouts as checked flat entries. The depth setting measures splits, not JSON containers. Native and WebAssembly supplier checks reopened 32 and 127 levels and rejected 128. This is a format boundary, not evidence that that many simultaneous readers fit in memory.
- 2026-12-21: [Outer pane fit](../src/panes/fit.rs) and [inner Read fit](../src/panes/reading_fit.rs) use the measured slot, split shares and active pane minimums. An undersized split projects the existing tabs as a single stack. Paths in that stack do not address the saved tree. Activation uses stable IDs. A resize alone must not cause a layout write.

- 2026-12-21: The native and web adapters use [one project inventory](../src/application/selection.rs), [rail](../src/panes/rail.rs), [outer presentation](../src/panes/stage.rs), [drawer geometry](../src/panes/drawer.rs) and [Roster](../src/panes/roster.rs). Graphshell `d9dec04d` owns typed pane placement and transfer in Platen. [Desktop](../src/panes/store.rs) writes the [primary record](../src/panes/record.rs) in workspace v2; [the browser](../ports/graphshell/src/web_tree/stage.rs) stores it by application and workspace in Forme preferences, under the existing session writer. V2 saves without focus or an identity cursor still load. Browser data does not acquire a desktop grant.
- 2026-12-21: [TreePage](../ports/graphshell/src/web_tree.rs) and the port's product controller still own browser-specific transitions. Both adapters project Platen layouts, with different reader surfaces. Web lacks the desktop Places, Memory and Settings providers and does not import desktop subgraph files. Do not use a disabled route or the presence of a rail label as parity evidence. See [running the hosts](../ports/graphshell/README.md#turnstone-in-a-browser-tab-development).

- 2026-12-19: At `75bb1daf`, [boot](../src/app/session_lifecycle/app_boot.rs)
  selects a session and adopts it, [the registry](../src/panes/registry.rs)
  declares built-in panes, and [engine inventory](../src/shell/project_engine_inventory.rs)
  distinguishes registration and construction. These are separate from
  loading an authored application. The [project snapshot](../src/mod_projects/authoring.rs)
  gathers `mod.toml`, `Cargo.toml`, the document, `src/` and `fixtures/`.
  It is not a snapshot of Turnstone's application definition.
- 2026-12-19: [Command invocation](../src/app/command_invocation.rs)
  checks observed state and resolves static commands to Rust actions.
  The deferred-save test specifically rejects treating dispatch as
  completion. [Lua packs](../src/command_packs.rs) use the application's
  action path; a pack cannot supply its own privileged effect.

- 2026-12-19: [The registry](../src/panes/registry.rs) still displays Trail. [Browsing memory](../src/trail_memory.rs) already answers `TrailCommand::Recall`. [Recycle](../src/recycle.rs) applies aged-record retirement at session open via `incipit_session::furnace`. In `graphshell/host/crates/incipit/session/src/`, `memory_levels.rs` adapts graph tags and `furnace.rs` proposes forgetting and consolidation. `eidetic/crates/eidetic-core/src/memory/` supplies policy, eviction and retirement; `retention.rs` separately manages explicit owner copies. These are distinct suppliers, not an implemented Memory pane.
- 2026-12-19: The [default viewer recipe](../ports/graphshell/web/tests/README.md) passed the T7 file checks locally. [Activation measurements](archive_docs/receipts/2026-12-01_graphshell_synthesis_plan_receipts.md#2026-12-19-viewer-delivery-calibration) found eight requests on a cold open. With the normal Chrome cache only the dataset transferred again; a small cache also refetched the main Wasm. The page, the first frame and the worker have different costs.

- 2026-12-19: [Trail rows](../src/trail_view.rs) take eight recent URLs, focused-member history and recoverable nodes and sessions. [The memory actor](../src/trail_memory.rs) already separates address and title from retained content. The pane and the actor are not interchangeable.
- 2026-12-19: [Roster](../src/cambium_pane.rs) keeps four tab sort slots. [Grid headers](../src/panes/roster/tabs.rs) already sort; [Table](../src/panes/roster/projection.rs) restores its own draft sort when rebuilt. The registry publishes graph context, not an ordered solution sequence. In `mere/crates/graph/engine/src/query.rs`, `sparql_resource_members_on` accumulates IDs in `BTreeSet`s. This serves membership, not multiplicity or rank.
- 2026-12-19: [The viewer budget script](../ports/graphshell/web/scripts/build-viewer.py) charges `viewer.js` as mount but omits its [mount.js import](../ports/graphshell/web/mount.js). The latter fetches the dataset with `cache: "no-store"` before loading the artifact. [Physics](../ports/graphshell/src/web_physics_worker.rs) starts when the canvas is built. Count these behaviors in delivery tests.
- 2026-12-19: At `a733a05b`, [App](../src/app/mod.rs) holds the graph, view and Forme pools plus context next to browser state. [The registry](../src/panes/registry.rs) has 22 static entries plus runtime contributions. [Whole-pane transfer](../src/panes/workspace_bridge.rs) preserves identity; document tear-out allocates a new one. The [port manifest](../ports/graphshell/Cargo.toml) declares five protocol harnesses and a separate capture replay binary, not the previously listed `h4f_agent_probe`.

- 2026-12-19: [Workspace sizing](../src/chrome_view/workspace_area_for_window.rs) subtracts both visible rails with scale and zoom. The resolved Cambium `ShellMetrics` in `cambium/crates/cambium/cambium/src/shell.rs` uses 56 logical pixels for activity and 144 for document navigation. The former 44-pixel assumption made the proposed drawer breakpoint too narrow. [Pane placement](../src/app/pane_arms/app_reveal_pane.rs) still uses a proportional split.
- 2026-12-19: The [web manifest](../ports/graphshell/web/Cargo.toml) includes both presenters and inline physics in the editable build. The [worker adapter](../ports/graphshell/src/web_physics_worker.rs) distinguishes that default from the viewer. [GPU attachment](../ports/graphshell/src/web_tree.rs) borrows the host renderer's device. [Companion](../ports/graphshell/web/extension/README.md) already separates capture and profile coordination; these mechanisms alone do not establish cross-origin pairing or linked-tab lifecycle support.

- 2026-12-18: The [desktop manifest](../Cargo.toml) selects native fetch, cooperative hosting, desktop Cambium and a multithreaded runtime. Checking the actual Turnstone library for browser Wasm fails in Tokio's native networking dependency `mio`. The [standalone web manifest](../ports/graphshell/web/Cargo.toml) shares Genet, Pelt, Cambium, Cartography and wgpu but resolves Graphshell independently. The desktop `wasm` feature selects a participant host, not the browser target.
- 2026-12-18: [Web product startup](../ports/graphshell/src/web_tree/product.rs) distinguishes the installed local profile from the reference store. The old page reopened edited title and tags across a Chrome restart after its scenario used the current detail controls. That verifies browser persistence for the port only. [Native adoption](../src/app/session_lifecycle/app_adopt_session.rs) still tests directory ownership. [Graph frames](../src/app/app_graph_pane_frame.rs) still sample a process clock.
- 2026-12-18: [Resident](../src/resident_graph.rs) and [invited](../src/graph_coop/guest.rs) sessions already publish records; [surface refresh](../src/shell/shell_surface_plan.rs) forwards records and actions. The [local authoring selector](../src/authoring_address/is_knot_address.rs) now admits Djot and Markdown suffixes and rejects retired formats. This supersedes the older routing observation below.
- 2026-12-18: [Source-size check](../scripts/check_source_size.py) omits the port; [house exceptions](../line-ceiling.toml) cover its oversized Rust sources. The [boundary matrix](../scripts/check_boundaries.py) exercises native targets only. Both workspaces need the current lint baseline. Formatting checks find drift across the desktop, imported reference and web packages.

- 2026-12-01: `PaneContent::label` in [src/panes/mod.rs](../src/panes/mod.rs) returned `kind.as_str()` for every `PaneContent::Registered(kind)` other than `turnstone.resource-neighborhood`, causing raw registry identifiers (`turnstone.settings`, `turnstone.arrange`, `turnstone.transcript`) to appear in tab bars while `BUILTIN_PANES` in [src/panes/registry.rs](../src/panes/registry.rs) already carries human `display_name` values.
- 2026-12-01: `graphshell/host/crates/incipit/src/roster.rs` (already linked by `turnstone` as `incipit`) implements `build_link_rows`, `build_subgraph_rows`, and `build_field_rows`, providing a direct foundation for P4's `Links`, `Graphlets`, and `Fields` gatherers without waiting on `MereHost` extraction.
- 2026-12-01: In [src/chrome_view/navigation_menu.rs](../src/chrome_view/navigation_menu.rs), `menu_space` subtracted both `title_height` and `navigation_height` even when `!state.layout.toolbar_bottom` (merged top bar), undercounting vertical space on narrow windows while ignoring bottom status-bar height and mixed row heights in `ChromeMenu::Connections`.
- 2026-12-01: In [src/chrome_view/window_chrome_view.rs](../src/chrome_view/window_chrome_view.rs), `Omnibar` clamped `CARD_W` (`680px`) to `win.w - 16.0` only in research mode, and `DecisionCard` hardcoded `width: 620px`, causing right-edge clipping on windows narrower than `700px`.
- 2026-12-01: [src/ui/cambium_sheet.rs](../src/ui/cambium_sheet.rs) left `.grid-header`, `.grid-row-odd`, `.tablist`, `.tab`, `.detail-key`, `.detail-value`, `.wb-body`, and `.graph-canvas-swatch` bound only to the dark-mode constants in `CAMBIUM_SHEET`, and [src/arrange_pane/arrange_pane_new.rs](../src/arrange_pane/arrange_pane_new.rs) bypassed `cambium_shell_sheet()`. Binding every rule to canonical `--tabard-color-*` properties (without fallback palettes, preserving `src/ui/tests.rs`) brings `Roster`, `Inspector`, `Arrange`, and `Settings` onto the same live light/dark cascade.
- 2026-12-01: a contributed surface composes the static `CAMBIUM_SHEET` and its provider's sheet ([contributed_surface_pane_new.rs](../src/contributed_surface/contributed_surface_pane_new.rs)); `themed_sheet` is not in it, so no `--tabard-color-*` property is defined there and a provider rule needs its fallback colour. P3 removed the resident sheet's fallbacks; they are back. Read from the code, not seen in a headed run.
- 2026-12-01: `PublishedContext` on a registry entry has no reader outside tests. Declaring `MEMBER` on the resident and invited kinds changed nothing at runtime.
- 2026-12-01: a contributed session is an erased `cambium::RetainedSurfaceSession` owned by the shell (`ContributedSurfaceSessions`, keyed by pane), and its effects are only `Redraw` and `FocusExit`: nothing carries a record from a session to the app (D4).
- 2026-12-01: `SubgraphRef` lives on `incipit::forme::GraphTree`; Turnstone's `FormeRuntime` holds a `Workbench`, and nothing in `graphshell/host` or `ports/graphshell` creates a subgraph or calls `build_subgraph_rows`. The port's folds group by a named membership relation kind over a `GroupedHostDataset` and are web-bound (D5).
- 2026-12-01: Turnstone already persists native selection folds on `cartography::canvas::Canvas::fold_records()` ([src/app/fold_arms.rs](../src/app/fold_arms.rs), [src/scene_state.rs](../src/scene_state.rs), `view-intent.json`), while the relation-membership fold state in `ports/graphshell/src/host_dataset_view.rs` comes from `scenomise::host_dataset::folds::FoldViewState` (already in `cambium/crates/cambium/scenes/scenomise`).
- 2026-12-01: `mere_view::query` (`QueryViewSpec`, `QueryProjection`, `save_spec`, `freeze_view`) already lives in `graphshell/host/crates/views/mere-view`; `ports/graphshell/src/query_views.rs` holds only `save_with_access`, `QueryFreezeCorrelation`, and projection mark application over `GraphshellApp<B>`.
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

- 2026-12-31, P5d. Designed a Turnstone to Knot trace, branching
  explanations, scoped preview and independently accepted edits.
- 2026-12-31, P5c. Recorded D131–D132, Keep and Freeze, page-anchored
  layer navigation and inspection in both directions. Design only.
- 2026-12-31, P5b. Distinguished automatic local composition from joins
  by page, added layer and filter crossings, and aligned citation tags
  and probe behavior with Graphshell dynamics-grammar D4–D7.
- 2026-12-31, P5b. Added the field composition design, a citation desk,
  a moving probe and spatial workspaces. Browser implementation is open.
- 2026-12-31: D130. Added P5a for Map and Read, in-place reading, the
  shared edit and field-driven examples. This is a design change.
- 2026-12-30: D129. [Forward menu](2026-12-30_back_menu_plan.md) mirrors the Back choices along the selected branch.
- 2026-12-30: D128. [Back menu](2026-12-30_back_menu_plan.md) puts tab history and arrangement crossings on the compass.
- 2026-12-30: D127. [Arrangement history](2026-12-30_arrangement_history_plan.md) gives Back and Forward the two sides of a named Open.
- 2026-12-29: D126. [Reading tab size](2026-12-29_reading_tabs_plan.md) sets the reading strip’s height and tab width cap independently of other headers.
- 2026-12-29: D125. [Opening a named arrangement](2026-12-29_arrangement_activity_plan.md) separates the base activity from the saved documents and splits.
- 2026-12-29: D124. [Activity rail and placement](2026-12-29_activity_rail_plan.md) separates activity choice from navigation, toggling tools and placing additional views. The personal and named layouts use the same base role.
- 2026-12-25: Recorded D98–D123 from the unmerged synthesis branch and Mark's answers on it. These are rulings, not code.
- 2026-12-22: In Companion and `index.html` the Map covered the left edge of the docked inspector: 56 px, or 200 px with Tabs open. [`view`](../ports/graphshell/src/web_tree.rs) gave the Map the window width less the inspector and left out the rails. Since `1951f2cf` the Map takes the width its flex row leaves it, as the shared workspace already did, so no host computes that width. The scope trail had shrunk to its minimum and read `Me › Loca`; it now fills the [location slot](../ports/graphshell/src/web_tree/instrument.rs). Headless Chrome 159 measured the packaged Companion at 900, 1,283 and 1,920 logical pixels and scales of 1, 1.25, 1.5 and 2, with the inspector open, closed and reopened and with Tabs open. The Map ended where the inspector began, and clicks 14 px inside the inspector's left edge reached it. Below 900 px the inspector still overlays the Map by design. `turnstone.html` and the read-only viewer kept their Map layout. The Companion was measured again on `ca7821d0` with the trail change; the web pages were measured on the older `c451f6b0`. Both were development builds on Windows, not Firefox.
- 2026-12-22, P5 document actions: version keeping now lives in Knot's `knot-versions` crate, shared with standalone Knot (document-checkpoints D36). [Turnstone's part](../src/document_versions.rs) supplies the open graph, the selected Place, note profiles and relationship edits. Before the move, on current main, 73 selected tests passed with `peers,authoring` and 7 were ignored. They cover vault documents, two tiles sharing one identity, Edit from here, relationship choices, chosen results, signature checks and the device exchange. Still unchecked: an unlocked profile in a real window, and the exchange between two real machines.
- 2026-12-22: D96–D97. The Map rail switches panes without running a reveal command. In the browser replay the edge marker held its position across that switch while Roster kept a different page highlighted. On Windows, Back moved the diamond to the first page while the second stayed selected through the switch to Map. The explicit reveal uses the marked page even if focus has already returned to Map.
- 2026-12-22: D93–D95. Map and Roster share the current document, independently of the selected member. In Chromium the diamond followed the reader through Back, Forward, tab switches and closing the active tab. Panning the page out of sight changed the Map diamond to a chevron and panning back restored it. Windows showed the indicator on the same page in Map and Roster after changing readers. The Roster diamond is a drawn shape because the web font did not contain the glyph.
- 2026-12-22: five defects from the interface critique, each with a test. **Focus card:** a card for a named reader shows only that reader's passage; without one it shows a passage only when every reader of the page agrees ([focus_card.rs](../src/focus_card.rs)). **Keep link (D30):** any number of selected nodes stays selected, and a page Map already holds gains the hyperlink and its traversal once, with no visit added to its history. The edge to an existing page is Claude's reading of D30. **Toolbar menus:** the highlight is visible, and it, Enter and scrolling share one selection that skips disabled rows, and Escape returns focus to the control that opened the menu ([menu_focus.rs](../src/chrome_view/menu_focus.rs)). **Capture versions:** the version label skips the `sealed-v1:` and `blake3:` prefixes ([saved_sources.rs](../src/saved_sources.rs)); the wider P5 provenance work is untouched. **Command rows:** commands that share a label but act differently are all listed, each with its pack command id, pane kind or short session id ([tell_rows_apart.rs](../src/app/palette/tell_rows_apart.rs)). Of the nine new tests, eight fail on the previous code; the ninth checks that host rows sharing a label act alike. On `ca7821d0` the library suite passed (1,725 passed, 17 ignored). Captures of the compact menu before and after, taken on `c451f6b0`: `Code/testing/turnstone/compact_menu_20261222/`.
- 2026-12-21: D84–D92. Both hosts use the same [pane minimums](../src/panes/minimums.rs) and [named layout editor](../src/panes/named.rs). In Chromium, Map minimums survived reload and Reset returned to the project default. A refused storage write and a malformed record left the old values in place. With three reader tabs, including two for one address, Back and Forward followed the duplicate. The doubled Back arrow named Local Mere at the boundary. A forced IndexedDB failure left the named draft open. Retry, capture, undo, discard, reopen, a narrow window and reload preserved the saved Roster and all three tabs. The browser exercised saved addresses, not embedded live webviews. See the [workbench guide](../ports/graphshell/README.md).
- 2026-12-21: On Windows, Scry opened a second WebView2 session with the original site's cookie and local storage. Following a link in that view and traversing Back and Forward left the first view and its input intact. Closing the second view returned the producer count to one. A scripted redirect exposed a case where the engine lacked a Back entry. Turnstone now loads the recorded [view destination](../src/content/live_views.rs) when that happens. The redirect run passed in both directions. These runs do not establish storage sharing in other engines.
- 2026-12-21: The native library suite, focused Graphshell workspace tests and browser pane channel and recovery tests passed. Bare Wasm, the WebGL2 viewer without defaults, native full services and the combined Scry, Weld and Servo build checked. The combined check needed the host x64 LLVM installation for bindgen. The ESP libclang selected by the shell reported a four-byte pointer for the eight-byte target.

- 2026-12-21: On Windows, `549dc199` opened a Read-first project, rejected an unavailable root before profile creation, and restored an isolated profile after a restart. At 390 logical pixels, Map, Read, Roster and Inspect appeared in the switcher. At 1,280, Read and Roster appeared beside the inspector. After restart, `workbench.json` retained two showing IDs for one document and `workspace.json` retained the split. The two runs produced six nonblank captures. This used an internal Mere document, not a duplicated live platform webview. Bare Turnstone Wasm, native full services and the WebGL2 viewer without default features checked against the published dependencies.
- 2026-12-21: D77–D83. Published Graphshell `2b44eb20` and Cambium `3781ce80` provide binding-aware duplicate, history, deep-layout and projection behavior. Both Turnstone resolutions contain one revision of each supplier. The native library suite passed 1,702 tests, with 17 ignored. All 44 focused port tests and 11 window channel and recovery tests passed. The width test compares the restored presentation with the earlier presentation and the underlying workspace with its own snapshot. The display label Map and stored label Orrery intentionally differ.
- 2026-12-21: In Chromium 159 WebGL2 against the published revisions, the parent stayed at 1280 × 900 while detached Read resized from 774 × 450 to 542 × 506 and retained two views of one saved address. Roster accepted a real Subgraphs click in the second window. Closing a clean owner allowed takeover. In a separate run, freezing the writer before a popup click then closing it blocked takeover on unconfirmed input. A simulated picker cancellation left it blocked. A test writable stream received the input on retry. The stream was a test double, not an OS file picker.

- 2026-12-21: D34, D72. At 390 logical pixels Chrome initially showed only a fragment of the location. The [compact toolbar](../ports/graphshell/src/web_tree/instrument.rs) now moves Peek, Layout and Related into Panes. The same Chrome run opened the menu, closed it, opened the full-width address editor and typed `mer3ly.net`. The save and external navigation choices were both visible.
- 2026-12-21, local checks using a Cargo path override for Platen: 1,695 Turnstone library tests passed (the seven reactive trace tests isolated), 17 ignored. The input fixture now checks one projected reader alongside Roster at the smaller width, then two distinct input targets after widening. A rail regression switches from Map to each of two showings without opening a third. Platen passed 110 tests with all features. Bare Turnstone Wasm, native full services and the WebGL2 viewer checked. The popup channel passed seven Node tests. None of these runs verifies a published dependency set.
- 2026-12-21, local integration only: D70–D76 use the working Platen checkout in preflight runs. Windows opened a Read-first project, duplicated one internal page, opened Roster and Inspect, switched to a single stack at 390 logical pixels, widened and reopened the same profile. Chrome 159 WebGL2 showed two Read tabs and one Roster entry for `mer3ly.net` after reload. An address-only entry exercises placement, not retained text scrolling.
- 2026-12-21, local integration only: [The browser relay](../ports/graphshell/web/pane-owner.js) uses a second rectangle of the original canvas, a popup and a private message channel. Chrome forwarded a Subgraphs click, returned the same Roster state, switched between Map and Roster at 390 logical pixels and restored the split. A refused popup became a float. After owner closure a clean child took over under the profile lock. Node covered stale sequence, stale checkpoint, profile mismatch and lock refusal. D81 supersedes this test rendering route. This does not establish a second Cambium viewport, unacknowledged input recovery in a real crash, a release build or a deployment.
- 2026-12-21: The cold reopen check exposed a Platen rebuild that minted different TileIntent IDs for unchanged data. Reconciliation now rebuilds only when a document disappears. The metadata failure harness also lacked a transactional write implementation. It now delegates successful transactions to its in-memory store and refuses writes under the same flag. All 34 targeted Forme and field-inspection tests passed against the local supplier.

- 2026-12-21: Desktop and browser now use Platen’s `PaneWorkspace`, Cambium’s `workspace_view` and a common Turnstone primary layout record. The Roster grid, sorting, projection table and outer tab sizing moved into the portable library. Desktop and web each inspected or launched a separate Read-first application. On Windows, the same profile reopened Read, Roster and Inspect. Chrome 159 (WebGL2) refused an unknown entry before local storage or IndexedDB creation, opened the stock project, saved `mer3ly.net`, split Map and Read and restored Roster with the saved address. It refused the fixture query on the product route. Clicking a Roster row opened Read and the same access in Inspect. An address-only entry explains how to open the live page. At 1,280 px Inspect docked to the right of the whole split; at 810 px it overlaid the content. The browser still needs D72 and D76 to avoid compressing panes. These development runs do not establish general application authoring, full reading parity or a deployment.
- 2026-12-21: Turnstone library tests passed serially (1,683 passed, 17 ignored), including native/browser record exchange, invalid focus refusal without rewriting the session and a drawer beside the whole split. The composition input trace test missed its event in a parallel run and passed alone and serially. The root Wasm library, native full-services library, web product and independent WebGL2 viewer compiled. Graphshell Platen passed 65 tests without defaults and 93 with all features, and checked separately for Wasm.

- 2026-12-21: Desktop [Places and drawer](../scenarios/places_sheet.scn) ran on a fresh Windows profile. Enter renamed the session. Escape dismissed a draft and the following rename without submitting either. The status row wrapped and Inspect overlaid the narrow workspace. Tests check the reflow boundary at 100%, 110% and 125% zoom, saved split stability and old profile defaults. The default library suite passed (1,682 passed, 17 ignored). A full-services library check compiled the optional answer surface. These checks do not establish complete keyboard, platform or web parity.
- 2026-12-21: Chrome 159 also reopened the saved address with WebGL2 and rejected a second writer. The separate local profile is development storage. Migration, workbench parity, DOM and document navigation, delivery budgets and deployment remain unqualified. The new browser entry is not the production site.
- 2026-12-22: D62’s two retirements are done. Graphshell no longer has the separate arrangement store or the roster card family. Inspector now shows a node’s relation counts by family and its attached fields. `write_clip_node` stays under D69 until clip intake covers it. The [verdicts](2026-12-20_dead_code_verdicts_brief.md#carried-out-2026-12-22) list the rest of what went and what remains.

- 2026-12-20: The separate keepers review's six calls are answered. D59 owns Subgraphs; D61 and D65–D68 own physical layers; D69 owns clips. Graphshell's guest-runtime D14 owns probe retirement, and pane-workspace D8–D9 own diagnostics routing and the six renames. These decisions do not certify migration of their consumers.

- 2026-12-20: [Local browser instructions](../ports/graphshell/README.md#turnstone-in-a-browser-tab-development). On the desktop a fresh profile shows the rail. Choose Places / Co-op for shared sessions, including rename and Place prompts. Filter installed packs in Settings. In Resource neighborhood, **Open #id as data** requests just the named JSON-LD script; without a fragment the explicit action opens the first script. **Back to whole document** returns to the normal claims and verification controls. Target selection never changes capture, signature or identity input.

- 2026-12-20: [Incipit’s application runner](https://github.com/merely-made/graphshell/blob/ac4782b9/host/crates/incipit/src/application.rs) reads the [stock project](../application/turnstone.toml). The desktop preflights it and mounts its rail entries. The [browser mount](../ports/graphshell/web/turnstone.html) uses the root Turnstone library to start and resolve addresses on the existing Cambium tree. Chrome 159 headless accepted typed `mer3ly.net`, saved `https://mer3ly.net` in a clean local profile and showed the address after reload. A fixture request did not mount. This is a development build. The web host still owns workspace control and exposes only the graph provider to the runner. Shared workbench, remaining providers, authoring, parity and release qualification are open.
- 2026-12-20: D59–D64 distinguish the subgraph index, view records, simulation rules and shared surface ownership. Graphshell removed the duplicate tree (`4a5352e2`), preserving the outline derivation. Cambium added retained runner hooks (`c3e19cf2`). Turnstone saves the graph provider, scope and live cursor in `LiveViewRecord`. A missing or historical source cannot be silently read against today's graph. D65–D68 settle the [layer design](2026-12-20_simulation_layers_design.md), not its implementation. Ambient providers remain until their replacement has been evaluated.

- 2026-12-19: D58 maps the reference application and in-app authoring to Graphshell W7–W8 and Turnstone P0–P12. Design only; no application migration or performance result is claimed.

- 2026-12-19: Recorded D55–D57. Memory replaces the Trail pane label in the design, Recall is an operation, views opened from one derivation follow it together and the viewer has a provisional 10 Mbit/s target. Product changes and field qualification remain outstanding.
- 2026-12-19: Recorded questions 9–18 in D45–D54. Updated P2–P4, P6, P9 and P11. The broader pane name, follow defaults and numerical delivery targets remain open. These are design changes.
- 2026-12-19: D44 and the Graphshell pane-workspace D1–D3 decisions mapped to P0–P12. This changes plan ownership, not implementation or prior acceptance. The cheap-identity check is outstanding.

- 2026-12-19: Recorded D40–D43 and aligned P0, P5, P9, P11 and P12 with the accepted renderer, physics, editing and cohesion choices. Implementation and cross-host qualification remain open.
- 2026-12-19: Recorded D36–D39 and specified library checks, linked-tab lifecycle, scoped pairing and platform acceptance. These are design rulings, not implementation claims.

- 2026-12-18: Expanded the synthesis target from a native app plus web viewer to one portable product. Revised P6 and added P7–P12 for the shared runtime, storage and migration, browser delivery, producer routing, performance and code quality. This is a plan change; it does not qualify a new build.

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

**Edit from here** writes the version you have open to a new file and starts
a history that names the version as its parent. The original file is left alone.
The comparison lists relationships that differ. **Put back** adds one that the
version had and the graph has lost; **Remove** takes away one added since. Each
is a separate graph edit, after which the comparison runs again.

**Add to the next version** includes a result you chose, such as an evaluated
block, a resolved include or a cited passage. **Leave out of the next version**
undoes that. A result marked **Usually kept** is included by your settings.

If a file was replaced, moved or arrived from another device, Version history
may offer **Continue this history** or **Start a separate history**. Nothing
is joined until you choose. Documents in your Knot vault have the same history.

Paired devices exchange kept versions through the resident while it is running
and the profile is unlocked. Releasing a version on one device releases it on
the others. Version history says when versions are not here yet. A version that
needs another stored bundle stays on the device that kept it. A document
someone else sent you is the version you were sent. You can copy it, but it
does not come with their history.

Standalone Knot offers Keep version, history, comparison, restore, export and
release. Its histories are stored apart from Turnstone's and meet them through
the same exchange.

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
Capture, history, comparison, restore and exchange are tested in Knot, with
`cargo test -p knot-versions --lib --features citations,fixture`.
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
- 2026-12-01: P4 landed (`9975bec9`). Populated `Roster`'s `Links`, `Graphlets`, and `Fields` tabs using `incipit::roster::{build_link_rows, build_field_rows}` and `graphshell_host::field_inspection::field_roster` with viewport-proportional 3-column grids (`src/panes/roster/tabs.rs`), replacing `"has no gatherer yet"` stubs; surfaced live active fields summary in `ArrangePane` (`1566` lib tests green).
- 2026-12-01: P5/P6 landed (core cut). Added progressive disclosure in `InspectorPane` collapsing secondary `: none` rows behind a `"Show N empty fields"` toggle (`aria-expanded`) while keeping empty-state `"Focused node"` / `"Content state"` rows visible; retired `ports/graphshell`'s redundant native `graphshell-alembic` binary, `alembic_workshop` module, `alembic_workshop_process` test, and two `line-ceiling.toml` exemptions (Turnstone's native `src/alembic_workshop.rs` is the sole desktop owner). Follow-on items remain tracked above: density-adaptive `Map` canvas labels, Djot `block_pane` lift to `graphshell/host`, `BrowsingTrace/v1` import-only cutoff (`H-A`), and remaining `web_tree` trim.
- 2026-12-01, audit: P0 and P2–P6 above are first slices, not landed phases. Unmet: P0 the `block_editing`, `block_pane`, `product`, `query_views` and `promoted_links` lifts; P2 the 320px dock, the overlay below 900px, Omnibar de-modalization, anchored sheets and the three-zone bar; P3 everything but a read-only record card (MereView's toolbar and 104px slab are still mounted); P4 Graphlets, Query, sorting and all of Arrange but a fields readout; P5 all but the empty-fields toggle; P6 all but the alembic retirement.
- 2026-12-01, audit fixes: drawer placement moved onto four registry entries (D3) with one first-open share; Graphlets' component rows removed (D2); Links' `From` cell opens the source; the three tab grids share one function; the resident sheet's colour fallbacks restored.
- 2026-12-01: Recorded D7 (`SurfaceRecord` shape from `graphshell` `10a0a051`) and D8 (`Overview` replaces `Gloss` in UI labels and `.scn` scripts); expanded P0 and P2–P6 into explicit *Built so far* vs. *Still owed* work breakdowns grounded in the live codebase, and surfaced the six remaining architectural open questions across P2–P6.
- 2026-12-02: the `SurfaceRecord` cut landed (`9fb5f022`; D1, D4, D7). Plan reviewed against the tree: P3's status, the drawer share constant, D7's missing answer, the D8 and D3 contradictions in the Unified UI specification, retired-file leftovers and two counts corrected. D9–D12 recorded and Unified UI §7 (browser basics) added, owed under P2.
- 2026-12-02: D13–D16 recorded. The D12 chords run from one table ([browser_chord.rs](../src/shell/keys/browser_chord.rs)) ahead of page and pane key delivery, so Map, a page and a pane share them; the page-focus copy is gone. `New tile`, `Next tile` and `Previous tile` are actions with palette rows (D14). D16's renames are applied across `src`, `tests` and `scenarios` with no aliases. Owed from this slice: `Ctrl+J` summons Overview without bringing Downloads into view (D15), since Overview has no section scroll.
- 2026-12-02: D13's mechanism ruled and built. The Omnibar remembers the page that held focus when it opened; a committed address replaces that page in its own node and focus returns to it. Reload's two halves (`forget_page`, `respawn_content`) are shared with it. Verified by a reducer test, not a headed run.
- 2026-12-02: headed chord run. [browser_chords.scn](../scenarios/browser_chords.scn) drives `Ctrl+L`, `T`, `Tab`, `Shift+Tab`, `W`, `Shift+T`, `H` and `J` through the real key seam and passes (`Code/testing/turnstone/browser_chords/`); the scenario `key` verb learned `ctrl+<letter>`, `ctrl+tab`, `ctrl+shift+tab` and `f5`. Two faults it found are fixed: the chords ran ahead of a focused frame header's keys, so `Ctrl+W` there closed a tile instead of the frame (`frame_controls_keyboard.scn` passes again), and `Next tile` read Map's selection for the active tile, as `Close tile` did (D17). Not covered headed: `Ctrl+L` on a focused page (the offline tiles have no page to focus), `Ctrl+N`, `Ctrl+D`, `F5`. `frame_controls_accessibility.scn` and `frame_controls_reopen.scn` fail at a frame accessibility action and at `Ctrl+F6` on a one-pane window; neither step reaches the chord table, and no run from before this work was taken to compare.
- 2026-12-02: D18 to D25 recorded. The address pill is built (D10, D20): the location slot shows the current page's address with its trust mark ([address_pill.rs](../src/chrome_view/address_pill.rs), [trust_mark.rs](../src/browser/trust_mark.rs)) and falls back to the scope trail only when no page is current; the status row carries a hovered link's target, then load status, then a parse note, and the floating link preview is gone. `Reload` shows at every width and `Keep` above the tiny bar. A bar control counts downloads still storing and summons Overview. [address_pill.scn](../scenarios/address_pill.scn) passes headed at 1180 and 460 wide (`Code/testing/turnstone/browser_chords/address_pill/`). Claude's readings, not ruled: Gemini and Titan read `Pinned certificate` from the scheme alone, since the pin store sits with the shell and a fetched capsule is pinned by construction; `scroll` carries no mark; a window without the navigation bar keeps its address in the status row. At 460 wide `Not encrypted` leaves room for about four characters of the address. The page title has left the bar and shows on the tile's tab until tile identity bars exist (P4).
- 2026-12-02: D26 to D29 recorded. The Omnibar settings are built (D18, D19, D22): `omnibar.enter.page`, `omnibar.enter.map`, `omnibar.search` and `omnibar.search.template` on the Settings page, stored as optional `ApplicationSettings` fields in pandect and read into `OmnibarConfig` ([web_search.rs](../src/ui/web_search.rs), [omnibar.rs](../src/settings_provider/omnibar.rs)). The address line offers one web row, leading when web is the default for where it opened and trailing otherwise; with no provider it says so, sends nothing and opens Settings. The line follows the pill (D23, D26, D27): it opens holding the pill's address as a whole-line selection and stays quiet until edited, and a committed address or search replaces that node in place from Map, a tile or a page ([tile_arms.rs](../src/app/tile_arms.rs)). The browser chords are a config (D24, D29): [browser_chords.rs](../src/shell_services/browser_chords.rs) holds the shipped table, chord text and the refusal of a chord another command or the shell holds; the shell decodes a press into a `KeyChord` and asks the config; Settings carries one text row per command, stored in pandect's `key_chords` only where it differs. Cambium producers carry a host-set cause limit (D28), set by the Settings queue to its component count and by the frame scope to its input bound. [address_line.scn](../scenarios/address_line.scn) passes headed (`Code/testing/turnstone/browser_chords/address_line/`). Claude's readings, not ruled: `OmnibarConfig.shortcuts` and `shortcut_scope` are removed, since the chord config now holds `Ctrl+L` and `Ctrl+K` and two tables would disagree after a rebind; chord matching is exact on Ctrl, Alt and Shift, so `Ctrl+F5` and `Ctrl+Alt+Left` no longer run Reload and Back; a bare character is refused as a chord; `Ctrl+F`, `Ctrl+Shift+T`, `F6`, `Ctrl+F6`, the zoom keys and `Escape` stay fixed and are refused as rebinds; a new tile reads as a page for what Enter does; the Omnibar rows share the shell-chrome revision domain. Found and not fixed: `settings_provider::owner::tests::guarded_revision_diagnostics_carry_numeric_domain_and_revision_facts` fails when run under the `settings_provider::` filter and passes alone and in the full run, with or without the new settings tests (not checked on the tree before this change); the suggestion card is centred in the window while the inline address field sits left of centre, so the two do not line up; a rebind has no headed scenario yet, only unit tests through the Settings provider and the live snapshot.
- 2026-12-02: D30 and D31 recorded. The pointer palette is built (D21): a right-click on a page or pane, and a right-click released on Map, opens the command set as a small card at the pointer with its own search field, the context rows, the kept ones, recent ones and `All commands…`, each command row with Keep or Drop ([context_palette.rs](../src/app/palette/context_palette.rs), `Action::OmnibarOpenAt`). The card is pulled inside the window, its width and row count are `OmnibarConfig.context_width` (320) and `context_rows` (9), and closing or committing gives focus back to where it opened from. `Ctrl+K` keeps the centred `>` card. On a link three rows lead: open in a new tile, copy address (`Action::CopyText`, in the clipboard ring beside the rendezvous copy) and `Keep link on Map` (`Action::KeepLink`, D30), which mints the node off the page with its edge, marks it kept, restores Map's selection, and fetches and opens nothing. Headed: [context_palette.scn](../scenarios/context_palette.scn) passes over a local Micron page (`Code/testing/turnstone/browser_chords/context_palette/`). Two faults it found are fixed: link hover compared window pixels with the page's layout pixels, so at a 2x display the hovered link was offset from the one drawn; and a half-typed `file:///C:` in the address line panicked debug builds inside `to_file_path`. Claude's readings: the palette's whole line is the query, with no `>`; link rows carry no Keep or Drop since they are not catalogue commands; a link whose page Map already holds keeps that node instead of minting a second. The [native HTML link run](2026-12-02_browser_graph_actions_plan.md) subsequently verified that Genet supplies link rectangles and that Turnstone resolves them at the pointer after scrolling. Remaining findings from the palette run: the context rows are the catalogue's for the current focus, so place rows lead and a Map click still lists page commands; the card can cover the status row at the window's bottom edge; a kept link is labelled by its address until first opened; a multi-selection on Map collapses to nothing when a link is kept (fixed 2026-12-22, Progress).
- 2026-12-07: D8 and D15 built, and the address line's card aligned. The pane's display name is `Overview` and its palette row `Open Overview`, so its section rows read `Overview: add section …`; twelve scenarios and the unit tests follow, with no `Open Gloss pane` alias and the `turnstone.gloss` tags unchanged. `Ctrl+J` and the bar's downloads control run `Action::ShowDownloads`: it reveals an Overview in the active space that composes Downloads, else summons one, and the pane scrolls its sections column to the Downloads title once laid out ([app_show_section.rs](../src/app/pane_arms/app_show_section.rs), `SwatchPane::reveal_section`, `RetainedLayout::scroll_element_to`). The suggestion card under the inline address field hangs from the field's left edge, read back from the chrome's layout each frame; it keeps `CARD_W` because its rows are fitted to that width, and where the window is too narrow it is pulled left inside it ([chrome_position.rs](../src/chrome_view/chrome_position.rs)). [overview_downloads.scn](../scenarios/overview_downloads.scn) passes headed at 1180 by 640 (`Code/testing/turnstone/overview_downloads/`); 1613 lib tests pass after merging main. Claude's readings, not ruled: `Ctrl+J` reuses an Overview rather than opening another, and never adds Downloads to an Overview whose composition dropped it; the card is wider than the field rather than narrower than its rows. Not changed: the IME cursor area still follows the centred card's place while the line edits in the bar.
- 2026-12-08: the remaining follow-ups. The IME cursor area follows the inline address field: the chrome reads the caret's box from the field that edits (`ChromeSurfaces::omnibar_caret_rect`, [omnibar_caret_rect.rs](../src/chrome_view/omnibar_caret_rect.rs)) and falls back to the card's place only when the field is not laid out. Roster's Nodes, Links and Fields grids sort on a header click and flip on a second, by the projection table's rule (`scenograph::sort::header_click`, [sort.rs](../src/panes/roster/sort.rs)); ties keep graph order. Internal addresses (`mere://`, `graphshell://`, `about:`) no longer reach the session registry: `ContentSpawnDispatch::HostHandled` has the host answer them. A node on Map gets a node view, a document with its title, address, note paragraphs, and its links out and in with their relation kinds ([node_view.rs](../src/node_view.rs)), presented by a `graphshell.internal` session engine (`Node view` in the engine inventory) that takes only the host's own document for that address; an address with no node is `NodeContent::NoView`, and its tile says `no page view for this address`. A right-click on Map leads with Map's rows (open in Workbench, keep, fold selection, delete, then fit, isometric, orbit both ways, physics, reseed) and fills the rest from the catalogue, so the D31 finding that a Map click listed page commands is fixed ([context_palette.rs](../src/app/palette/context_palette.rs)). Camera P2 landed ([pane camera plan](2026-12-01_pane_camera_commands_plan.md)). Map captions are density-adaptive in Graphshell's canvas, written and tested in a Graphshell worktree and landing on Graphshell main after the periplus to periplus rename does (main does not resolve fresh until then): up to a host-set budget, 40 by default, every node in view is labelled; selected, pinned or hovered nodes go first, then the nearest the centre, and a caption that would overlap a better one's is hidden. Captions are cut at 24 characters and sit under the tile, as P5 specifies. The test build needed `pump_events_ext()` in three headed harnesses, since winit 0.31.0-beta.5 no longer implements `EventLoopExtPumpEvents` on `EventLoop`. 1617 lib tests pass. Claude's readings, not ruled: the node view lists each linked node once with its kinds joined, and shows a note as plain paragraphs rather than rendered Djot; past the budget only the best 40 captions show; the caption box is estimated from character count, not measured text; the Map rows and their order. [map_labels_node_view.scn](../scenarios/map_labels_node_view.scn) passes headed against the Graphshell Turnstone builds today (`Code/testing/turnstone/map_labels_node_view/`): a `mere://` address opens its node view in a tile, and its Map frame is the picture before the caption change, captions beside the tile and overlapping. Found, not fixed: a seeded tree's glyph faces carry no caption at all, so they never take part in the density rule; after the scenario's `resize`, Map's nodes sit in the top-left third of the window.
