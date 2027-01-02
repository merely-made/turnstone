# User-agent taxonomy: open work

**Date:** 2026-11-02
**Status (2026-11-02):** cut 2026-11-02 from [the user-agent taxonomy plan](archive_docs/2026-11-02/2026-08-03_user_agent_taxonomy_plan.md), archived whole with its August inventory and October browser appendix. Landed in the archived plan: U0 downloads (2026-08-21), U1 find in page (accepted 2026-08-26), U3 reader lane, B0 engine inventory (qualified 2026-10-05), B1 Windows Scry and B2 direct Weld (bounded slices qualified 2026-10-06). Open: U2 view source, U4 bookmark taxonomy, B3 Servo/Graft, B4 browser operations and the residual gates below. **Status (2026-12-09):** scope rows O10 to O22 added from the browser anatomy gap review (origin, profile, device and app).

**Status (2026-12-13):** D26 implements the compass history cues. The combined Windows host runs Graft/Servo 0.9, Weld and Scry. Windows consumer checks and limits are in Progress. Cross-platform and residual checks remain open under O3 to O6 and O20. Product forks O8 and F1 to F8 are ruled (D5 to D7, D18 to D25), and O10 to O22 owners and evidence are reconciled against Genet, Inker, Graphshell and Dramatis.

**Status (2026-12-26):** the page cache D27 rules is built, from Genet to Settings. O24 says what it does and what it doesn't reach. The site record D5 and D8 rule is built too, with what pages store; O10 names the parts that wait for an engine. Content blocking (D21) is built, for the pages Turnstone fetches itself and for those in Weld, Scry and Servo; O14 names what it doesn't reach. The network settings of O16 are built for what Turnstone loads itself.

**Status (2026-12-31).** D28 refines D11. The scripted Genet engines can
open a live child after a verified click. Ask offers the link actions.
Block suppresses the request. A surface that reports only a URL still
takes the link path under either permissive setting. A second site
can ask to open a third. Its own site setting decides.

**Status (2027-01-02).** D29 reopens browser extensions, which D21 had
ruled out. uBlock Origin Lite, Dark Reader and Bitwarden ran in Weld and
in Scry in a test host outside Turnstone. O25 holds what worked, what
didn't and what is open. Nothing is built in Turnstone.

## Rulings in force

Cited in the archived plan, not re-decided: the Servo profile ruling (Mark, 2026-10-06: an explicitly named, configurable Servo profile shared by its views in the process; L399-406; Scry and Weld per-node profile baseline superseded for user-facing profiles by D18), Mark's 2026-10-05 direction to orchestrate the taxonomy around the wgpu trio, which "is an application consumer pass" and authorizes neither publication nor a new universal browser runtime (L167-171), the authorization of the coordinated graph-semantics consumer patch (L458-460) and U14 of the unusual-protocols plan. The archived plan numbers its steps U0 to U5 and B0 to B4; those are steps, not rulings, and stay grandfathered. DOC_POLICY section 11 applies forward from 2026-11-02; new decisions are keyed `user_agent_taxonomy D<n>`.

## Decisions

- **D1. receipts leave the repository (Mark, 2026-11-02).** Mark, 2026-11-02: "Move all, fixture to tests/". The B0 to B3 receipts (`browser_engine_inventory_20261005`, `browser_scry_windows_20261005/6`, `browser_main_integration_20261006`, `browser_supplier_integration_20261006`, `graph_semantics_p2_20261005`, `browser_a11y_20261007`) are in `Code/testing/turnstone/receipts/`, cited as paths. Applies DOC_POLICY section 8.
  Links: area receipts · summary receipts moved to Code/testing/turnstone

- **D2. cut the plan, drafts first (Mark, 2026-11-02).** Mark, 2026-11-02: "Everything, drafts first". The plan is cut under DOC_POLICY section 8. Replaces the 2026-08-03 plan.
  Links: area documentation · summary plan cut to open work

- **D3. hashes (Mark, 2026-11-02).** Mark, 2026-11-02: "Live docs: local + sibling". The archived plan's 2026-10-05 pins (Turnstone `74a4689`, Mere `7e0cf33e22`, Genet `e86fa4feb3`) are historical and not carried; the root manifest now tracks `branch = "main"` rows. Hashes with no equivalent on main (`1d44e5dd`, `f68af0dc`) or several (`db4ee312`) stay as text. Mapping: [the receipts file](archive_docs/receipts/2026-08-03_user_agent_taxonomy_plan_receipts.md).
  Links: area documentation · summary live docs cite main hashes

- **D4. the q-pc handoff's item 6 lands here (Mark, 2026-11-02).** Mark, 2026-11-02: "Everything, drafts first". Item 6 of the archived q-pc handoff (a general source-view consumer and named collections, U2 and U4) is O1 and O2; its clip-system contracts are in [the retained clip receiver plan](2026-11-02_retained_clip_receiver_plan.md). Draws on the 2026-10-14 QPC lane handoff.
  Links: area documentation · summary extracted item

- **D5. a site is an origin node with facets (Mark, 2026-12-10).** Mark, 2026-12-10: "Origin node with facets" (fork F1). A site is a graph node class per origin; its permissions, data and overrides are facets, so "forget this site" and cookie inspection are projections over it. See O10.
  Links: area user agent · summary site record is an origin node

- **D6. pages without a pane run as residents (Mark, 2026-12-10).** Mark, 2026-12-10: "Resident lifecycle" (fork F2). Background registrations (notifications, service workers, push) run as residents under `src/resident_admission.rs`; PWA install is a resident kind. See O19.
  Links: area user agent · summary pageless pages are residents

- **D7. updates and security services get their own plan (Mark, 2026-12-10).** Mark, 2026-12-10: "Own plan" (fork F3). O11 and O21 move to [the release hardening plan](2026-12-10_release_hardening_plan.md), which also takes the malicious-site list question.
  Links: area user agent · plans release-hardening · summary release gates leave this plan

- **D8. site engine (Mark, 2026-12-12).** Mark: "Keep Livery as default; let me remember an engine per origin, with a page override taking precedence." Origin means scheme, host and effective port. An unavailable site engine stays remembered but is skipped. See O10.
  Links: area user agent · draws on user-agent-taxonomy D5 · summary origin engine preference below page overrides

- **D9. device loss (Mark, 2026-12-12).** Mark: "Recover the shell, retire affected pages and offer explicit reload." Process state and profiles survive the device generation. Do not automatically replay a navigation. See O20.
  Links: area user agent · summary explicit reload after hosted device loss

- **D10. ordinary links (Mark, 2026-12-12).** Mark: "Both palette commands, plus Shift-click to add a linked node without opening it and Ctrl-click to open a linked node in a tile where the engine reports that intent." See O8.
  Links: area user agent · summary link actions and modified clicks

- **D11. child contexts (Mark, 2026-12-12).** Mark: "Host a real child tile for verified user gestures when supported; otherwise offer the link actions without opening anything automatically." A URL notification is not a live child, and later modifier state cannot attest to its gesture. See O8.
  Links: area user agent · summary child admission depends on live context and gesture

- **D12. engine downloads (Mark, 2026-12-12).** Mark: "Use Turnstone’s configured Downloads folder for both; show actual engine transfer outcomes and keep the source page open." Engine transfers are not receipts of session byte custody. See O6.
  Links: area user agent · summary Weld and Scry use the configured download directory

- **D13. Mozilla dependency (Mark, 2026-12-12).** Mark: "Drop the 40-file patch and use the unmodified registry normalizer." The collator still needs the two ICUs' version ranges reconciled. See O5.
  Links: area user agent · summary registry normalizer for Servo 0.9

- **D14. Scry authentication (Mark, 2026-12-12).** Mark: "Label it ‘server or proxy’ with the requesting authority and ask each time. Never save or replay these credentials in Turnstone." WebView2 supplies no server/proxy discriminator. An unknown protection space is ineligible for credential memory even outside the prompt. See O3.
  Links: area user agent · summary ambiguous authentication is one-shot

- **D15. Scry event delivery (Mark, 2026-12-12).** Mark: "Fix the shared queue in wgpu-scry and test that both readers see each event once, in order." The legacy and ordered APIs are alternative readers, not a request to mix two polling paths on one page. See O3 and O6.
  Links: area user agent · draws on user-agent-taxonomy D12 · summary both Scry poll APIs retain transfer and menu order

- **D16. Interrupted CEF downloads (Mark, 2026-12-12).** Mark: "Fix Windows, macOS and Linux together. Report final bytes and the interruption reason, then retire the transfer." An interrupted item need not also be complete. See O4 and O6.
  Links: area user agent · draws on user-agent-taxonomy D12 · summary interruption is an independent terminal outcome

- **D17. Windows Servo runtime (Mark, 2026-12-12).** Mark: "stage the matching ANGLE DLLs beside turnstone from cargo’s build output." Use the `mozangle` output and executable reported by the same build, including cache hits. A partial runtime leaves Servo unavailable instead of risking a construction panic. See O5.
  Links: area user agent · draws on user-agent-taxonomy D13 · summary Stage the matching ANGLE pair for Windows Servo builds

- **D18. engine profiles per Turnstone profile (Mark, 2026-12-12).** Mark: "One shared directory per engine inside each Turnstone profile, without cross-engine cookie copying" (O8(i)). Each user-facing Turnstone profile gives Livery, Servo, Scry and Weld one shared engine root by default, lifting Scry and Weld from per-node directories while keeping per-node isolation available as an explicit node override. O10 and O13 inspect and clear all engines in a profile together without copying cookies or site storage across engines. See O8 and O13.
  Links: area user agent · summary one shared root per engine in each profile without cross-engine cookie copying

- **D19. chained back navigation and arrow cue (Mark, 2026-12-12).** Mark: "2, maybe we can use a color cue on the widget's arrow to show the difference? or something like that" (O8(ii)). Pane Back walks the pane's live `WebSurface` history first and, once exhausted, steps back to the predecessor visit in Trail and scope navigation (`App::compass_step` in `src/scope_navigation.rs`). The navigation arrow in `cambium::scope_navigation::ScopeControls` distinguishes in-page steps from cross-node Trail steps using a color cue paired with a non-color glyph or mark and an explicit accessible label. See O8.
  Links: area user agent · summary Back chains surface history into Trail with color and shape cues on the arrow

- **D20. profile state sync boundary (Mark, 2026-12-12).** Mark: "Local by default, with opt-in personal-fleet sync (never in multi-member shared places) for portable preferences (chords, origin engine/appearance/blocking overrides), keeping trust and hardware grants (camera, mic, location, cert exceptions) and cookies strictly device-local" (fork F8). Shared places carry graph data only. Across a user's own devices, portable preferences can opt into personal sync, while hardware permissions, certificate exceptions, cookies and site storage remain on the device where they were granted. See O13.
  Links: area user agent · draws on user-agent-taxonomy D5 · summary portable preferences can opt into personal sync while grants and cookies stay local

- **D21. filter-list content blocking without WebExtensions (Mark, 2026-12-12).** Mark: "Built-in filter-list engine (adapting an established Rust EasyList/uBO matcher) wired into netfetcher for Genet and into Inker's adapter interception/rule-list hooks for hosted engines (naming any unfiltered path), configured by user list URLs and O10 site toggles; rule WebExtension compatibility out" (fork F4). WebExtension API compatibility is out of scope (reopened by D29). See O14.
  Links: area user agent · draws on user-agent-taxonomy D5 · summary built-in filter-list blocking across netfetcher and Inker adapters without WebExtensions

- **D22. WebAuthn, passkeys and autofill authority (Mark, 2026-12-12).** Mark: "Route WebAuthn/passkeys and autofill to OS platform authenticators/FIDO2 and KeePassXC (applying dramatis custody D14(E)), keeping Personae strictly for persona material" (fork F6). Draws on `dramatis/design_docs/2026-12-04_custody_standards_plan.md` section 8 (custody D14(E)). Personae never holds web relying-party passkeys or form credentials. See O15.
  Links: area user agent · summary WebAuthn and autofill route to OS authenticators and KeePassXC rather than Personae

- **D23. local-first page translation (Mark, 2026-12-12).** Mark: "In scope as an optional local translation servitor (or user-configured endpoint URL, off by default), keeping page text local unless the user configures a remote service" (fork F6). Translation preserves the source node and never calls a hardcoded cloud endpoint. See O15.
  Links: area user agent · summary optional local translation servitor or user-configured endpoint

- **D24. picture-in-picture placement (Mark, 2026-12-12).** Mark: "Support both: an in-app pinned corner tile by default, detachable into an always-on-top auxiliary OS lens window on the shared wgpu device" (fork F5). Both modes composite on Turnstone's unified wgpu device (`src/shell/lens/present_native_lens.rs:23`). See O17.
  Links: area user agent · summary pinned Stage tile promotable to an always-on-top auxiliary OS lens window

- **D25. built-in PDF content class; print stays out (Mark, 2026-12-12).** Mark: "PDF viewing in scope as a built-in turnstone.pdf content class (find, zoom, page navigation, and clip support across all engines); Print stays out of scope" (fork F7). PDF viewing does not rely on an engine's private chrome. See O22.
  Links: area user agent · summary built-in turnstone.pdf content class across engines while print stays out

- **D26. Compass cues (Mark, 2026-12-13).** Refines D19. "Single chevron for page history, accent double chevron for Trail, mirrored on Forward." See `cambium/design_docs/cambium_docs/implementation_strategy/2026-12-05_mere_title_bar_plan.md`.
  Links: area user agent · amends user-agent-taxonomy D19 · summary page and Trail cues in both directions

- **D27. Keep a page cache on disk (Mark, 2026-12-23).** Asked whether page fetches should keep a cache, how large and for how long, Mark first asked: "looking at Firefox and chrome, what is their solution? Do the standards have anything to say?" Both keep one on disk per profile, split by the site being visited, and use memory only for private windows. RFC 9111 leaves a cache optional and names no size; the Fetch standard asks for the split. Offered "On disk, as they do" or in memory only: "I'm down with 1, though is 2 necessary for the extension/pwa?" It is not, because the browser around them fetches and caches. The option as chosen: 320 MB to start, set in Settings; one button clears cache and cookies; an HTTP/3 offer lasts as long as the site states. A private window, should one ever come, uses memory only. See O24.
  Links: area user agent · draws on user-agent-taxonomy D18, user-agent-taxonomy D20 · summary an on-disk page cache per profile, split by visited site, 320 MB by default, with a button that clears it and cookies

- **D28. A verified click under each new-window setting (Mark, 2026-12-31).** Refines D11. Mark: "Offer the link actions under Ask, open a live child under Open them, and respect Block." A URL alone still lacks a gesture and a session.
  Links: area user agent · amends user-agent-taxonomy D11 · draws on user-agent-taxonomy D20 · summary Ask offers link actions, Open them hosts a verified live child, Block suppresses requests

- **D29. Browser extensions are in scope again (Mark, 2027-01-02).** Amends D21. Mark: "I will reopen it because that was probably just about ad blocking, I would imagine." He asked that extensions work with Genet, and how the engines Turnstone can embed could run them: "How can Weld support extensions? Chromium extensions?" The built-in filter lists of D21 stay. Which engines come first, where extensions are installed from and how they are granted access are not ruled. See O25.
  Links: area user agent · amends user-agent-taxonomy D21 · summary browser extensions are in scope again beside the built-in filter lists

## Open work

### O1. U2: view source

Built 2026-12-23. Zoom is accepted on Livery and Windows Weld (2026-08-27; Weld effective readback stays Partial, L113-115).

- **Asking for it.** Ctrl+U (`browser.view_source`, rebindable), "View source" in the command list, the page's context ring, and `mere.dispatch('view_source')` in a script. The source opens as a tab beside its page, named "Source: ...". It is a second view of the same page, so it adds nothing to the map. Asking again shows the tab that is already open.
- **Which bytes.** The bytes the page was drawn from, when Turnstone holds them. A page drawn by a hosted engine (Weld, Scry, Servo) does not hand its bytes over, so its source is fetched separately, and the tab says that the copy can differ from what the page shows. A page still loading shows what has arrived. `file:` and `data:` addresses are read again. A page Turnstone makes itself has no source, and the command says so.
- **What it shows.** Address, type, encoding (marked when it was guessed), size, time fetched, then numbered lines. HTML, CSS, JavaScript and JSON are coloured.
- **Where.** Engine `turnstone.source` (`src/page_source.rs` and `src/page_source/`), tab and copies in `src/reading_view/source.rs`, session in `src/shell/page_source.rs`. It is also in the Inspector's list of viewers.
- **Settings**, in the project file under `[workspaces.main.settings]`: `source.shown_kib` (4096), the most of a page that is shown; `source.coloured_kib` (1024), the most that is coloured; `source.wrap` (true). The first two are starting values and have not been tuned.

JSON, script and style addresses used to download. They now open in the same viewer, unless a JSON document has a linked data reading, which still wins. The HTML standard's "load a document" steps show the same types as text.

Exact bytes from a hosted engine stay with [the page capture plan](2026-08-28_page_capture_plan.md).

**Done when:** "view source opens for any fetched node" (L121-122), with the capability report preceding the control so unsupported engines stay honest. The walkthrough `scenarios/view_source.scn` ran to its end on Windows and on Linux (Wayland), with every capture looked at. Remaining: a hosted page on a real build, and the walkthrough on macOS.

### O2. U4: bookmark taxonomy

Built 2026-12-24. A bookmark folder is a named collection: an ordinary page of the graph with the class `graphshell.collection`, and a membership relation to each of its pages. Keep and discard stay the athanor's (L135-139), and `src/place/captured_collection.rs` is a different concept.

- **What it is.** `incipit::collections` in Graphshell holds the structure ([its section in the Roster document](https://github.com/merely-made/graphshell/blob/main/design_docs/graphshell_docs/design/2026-06-07_graph_roster_and_frame_taxonomy.md#21-named-collections-2026-12-24)): address `mere://collection/<id>`, class facet, title, and `containment.collection-member` from the collection to the page. There is no store beside the graph, so saving and queries need nothing new. A page can be in several collections, and a collection can hold collections, never itself.
- **Asking for it.** "Add to collection…" is in the Map's context ring and the command list, for the selected pages or the page being read. "Remove from collection…", "Rename collection…", "Select the pages in …" and "New empty collection…" are in the command list. The first three ask in the address bar (`OmnibarMode::Collections`), which lists the collections that fit and offers the typed name as a new one. Enter does nothing until there is a row to choose.
- **Where it shows.** On the Map as a page with its links; in the Roster's Subgraphs tab, first and by name, where a press opens it; and on its own page, which lists its pages and follows an edit while it is open. "Page connections" can edit a membership like any other link.
- **From a script or a pack.** The actions `new-collection` (`name`, `pages`), `add-to-collection` and `remove-from-collection` (`collection`, `pages`) and `rename-collection` (`collection`, `name`) are in the Author ring, `select-collection` in Dispatch. A pack can also write the same page and relations into the graph itself: a page that contains others counts as a collection without the class, so a pack can define siblings.
- **Classes.** The host used to make every `mere://` page a note again. It now leaves a class alone that it doesn't own (`given_elsewhere` in `src/content_classes.rs`).
- **Scopes.** A behavior that watches a collection wakes for the pages in it (`src/behaviors/ancestry_scopes.rs`). Derived URL containment runs from the page to its container and membership from the collection to the page, so the two are read in opposite directions there.
- **Delete and recover.** The recycle bin keeps the members and holders of a deleted page beside its facets, so a recovered collection holds the pages that are still on the Map, and a recovered page returns to its collections.

Left: importing and exporting bookmark files of other browsers.

**Done when:** a user can curate a named collection and it is a pack-expressible structure, not a privileged store (L138-139). The walkthrough is `scenarios/collections.scn`.

### O3. B1 residual gates (Windows Scry)

The earlier adapter inventory (L441-443) predates typed find and zoom, the ordered key and IME queue, and WebView2 permission and authentication deferrals. Check support on the installed runtime. A missing controller interface must report unavailable. Test request withdrawal on navigation, refusal and timeout, D14 one-shot sign-in, Unicode and physical keyboard input, native sandbox bootstrap, lenses and rehosting. Correlated capture and PDF, DevTools opening and foreign accessibility projection remain separate gates.

**Done when:** each gate is stated as a done-condition against the adapter's current release, or dropped by Mark.

### O4. B2 residual gates (direct Weld)

Keep accepted script and cookie completions out of diagnostic strings (L283-285). Distinguish CEF popup widget paints from new browsing contexts. Check the current page and widget together at multiple display scales, hidden and revealed, and after device loss. Capture, native children and browser-owned transfers each need their own evidence (L289-290).

**Done when:** each has a done-condition and a receipt, or is dropped.

### O5. B3: Servo/Graft consumer

Graft now targets Servo 0.9. The earlier three-engine build (L17) is not evidence for the new binary. Check the intermittent white reopened Servo A (L295-312), the foreign-tree action and text limits recorded against 0.7 (L596-628), the fontsan exactly-one decoder guard (L559-564, L585-586) and the current engine versions separately. A commit event is not preedit support.

**Done when:** the B3 done-condition holds: an upstream Servo page renders in the current device, takes input, reports supported controls, survives resize and teardown, and its accessibility subtree and actions reach UIA, NSAccessibility and AT-SPI with receipts (L314-321). The same gates are listed in [the browser surface plan](2026-11-02_browser_surface_implementation_plan.md).

### O6. B4: browser operations lane

The link palette and per-admission engine transfer records are host projections. An address-only new-window event is not an opener-preserving child (D11). Browser-owned downloads go to the configured directory without depositing an invented hash or claiming session byte custody (D12). External schemes, full child lifecycle, profile management, inspection and capture remain open (L323-331).

**Done when:** every exposed action has an exact target, a capability-backed offer, a terminal observable result and the specified restart and privacy behavior; absent backend functions stay attributable and visible (L329-331).

### O7. Graph-semantics P2 consumer patch

Prepared and authorized but unapplied (appended Replay variants, an exhaustive `behaviors.rs` match, six regressions); "compatible dependency and main integration review remain open" (L452-470, L520, L586-587).

**Done when:** the patch is applied or retired against current Mere, and its six regressions run.

### O8. Product forks Mark owns (ruled)

(i) Ruled 2026-12-12 as D18: one shared engine directory per Turnstone profile by default (per-node isolation as an explicit override), without cross-engine cookie or storage transfer; governs O13. (ii) Ruled 2026-12-12 as D19: pane Back walks `WebSurface` history first and then chains into Trail and scope navigation (`App::compass_step` in `src/scope_navigation.rs`), with color plus non-color shape and label cues on the navigation arrow (link and child admission ruled in D10 and D11). (iii) Absorbed 2026-12-10 into O10 under D5.

**Done when:** closed by D5, D10, D11, D18 and D19; implementation gates sit in O10, O13 and Cambium's `ScopeControls`. For D26 the announced step and dispatched command must agree before, during and after a page traversal, and when only Trail remains.

### O9. Release qualification

The authoritative release plan is `wgpu-graft/design_docs/2026-11-01_triplet_release_plan.md`; Turnstone is an additional consumer and publication needs its own authorization (L335-341). Scry's Intel capture cadence and native Mac cadence still fail, NVIDIA jobs are queued (L472-476, L503-508). A parallel network sync-round failure passes in isolation and its suite "is not reported as clean" (L496-497).

**Done when:** the release plan's hosts pass and a registry-only consumer proof exists.

## Scopes beyond one browsing context

Added 2026-12-09 from the browser anatomy gap review (Chrome and Firefox against this plan) and reconciled 2026-12-12 against `turnstone`, `genet`, `inker`, `graphshell`, `mere` and `dramatis`. O1 to O9 cover what one browsing context owes. The rows below are keyed by the scope that holds the state: **origin** (one site, across panes and engines), **profile** (one person's browser state), **device** (the OS and hardware), and **app** (Turnstone keeping itself working). **Owner** names the repository that builds each seam: Turnstone (host, chrome, settings), Genet (DOM, `netfetcher`, Livery, storage seams), Inker (shared surface vocabulary and engine adapters), Graphshell (Cambium, `mere-fetch`, `command-packs`), Dramatis (identity boundary), or the engine (Servo, Scry, Weld). Support is counted at the four levels in Findings: an engine's own UI (a Weld certificate page, a CEF PDF viewer, engine DevTools) does not close a row until Turnstone consumes it with evidence. Every behavior below that has a sensible default is a user setting, not a constant. All forks in O23 are now ruled.

### Origin

#### O10. Site record

Built for everything an engine reports or lets us change today (**Ruled:** D5, D8). Absorbs O8(iii), cookie inspection.

- **The surface** is the section Sites in Settings (`src/settings_pane/site_controls.rs`): a list of the sites something is kept for, and one record at a time. `Action::Site` (`src/app/sites.rs`) opens and changes it, from the Connection report and the palette too. `src/sites.rs` gathers the list and the record from what the app and the shell hold.
- **A map keeps** the engine, the zoom, the rule for new windows and the switch for filter lists. They are facets on the origin's fixed id (`web.origin_viewer`, `web.origin_zoom`, `web.origin_new_windows`, `web.origin_filtering` in `src/session/web_facets.rs`), so they go along when a session is shared (D20). A page's own engine and zoom come first. Changing a site's zoom, engine or filter lists reaches its open pages at once.
- **The profile keeps** permissions (`src/web_policy/sites.rs`), cookies, the page cache, the list of HTTPS-only sites and the HTTP/3 offers. All but the permissions go by registrable domain, because cookies do. The record names the domain when it is wider than the site.
- **What pages store** (`localStorage`, `sessionStorage` and databases of pages with scripts) lies in one file per profile, `page-storage` in the data folder (`src/page_storage.rs`), through Genet's [page storage](https://github.com/merely-made/genet/blob/main/design_docs/2026-12-26_page_storage_plan.md). The file opens when the first page with scripts does, so a build without `scripted-webgl` has none. A tile keeps its `sessionStorage` while it stays open, and links and Back stay in it. The record shows items and size for each address, never the values.
- **The origin node** (D5) is optional. "Put on the map" adds it: class `turnstone.site`, address `mere://site/<origin>`, and a page that lists the site's pages on that map. The settings need no node.
- **Hosted engines** keep their own cookies. The shell asks each one through a page open in it (`src/shell/sites.rs`) and lists what it answers. One that has no open page, or can't list cookies, is named in the record. A cookie's value stays in the shell: the record holds names, domains, paths and dates.
- **Forget this site** clears the map's settings, the permissions and saved sign-ins, and for the whole domain the cookies, cached pages, what its pages stored, HTTPS-only entries and HTTP/3 offers. The site's pages stay.

Left:

- Autoplay (O17) joins the record when an engine can follow it.
- No web view reports what pages store in it, and the record says so.
- A site that answers with `Clear-Site-Data: "storage"` doesn't empty what its pages stored yet.
- A hosted engine's cached pages, storage and own permissions can't be cleared per site: Inker has no call for that (O13).
- Forgetting a site leaves the settings other maps keep for it.

**Owner:** Turnstone (origin node class and surface); Genet (durable `StorageProvider` and IDB enumeration); Inker (cookie and storage enumeration through adapters); engine (storage APIs). **Ruled:** D5 (an origin node with facets), D8 (origin engine preference below page override).

**Done when:** for any origin, one surface shows its permissions, engine route, zoom, autoplay and popup policy, content-blocking toggle, cookies and site storage (for each engine that reports them), each can be changed there, and "forget this site" clears all of them; engines that cannot report or clear a kind are named as such.

#### O11. Certificate and transport security

Moved 2026-12-10 to [the release hardening plan](2026-12-10_release_hardening_plan.md) (D7).

#### O12. Language and appearance per site

App appearance is a Tabard projection (`src/appearance.rs`). Genet's Livery already evaluates `(prefers-color-scheme)` and `(forced-colors)` media queries (`genet/components/livery/src/media.rs:534-585`), while scripted `fetch` defaults unset `accept-language` headers to `*` (`genet/components/script-runtime-api/fetch.rs:1954`) and Turnstone exposes neither a language list nor encoding overrides.

**Owner:** Turnstone (settings, per-site overrides); Genet (`netfetcher` and Livery media-feature inputs) and Inker (adapter forwarding); engine.

**Done when:** Accept-Language comes from a user language list; prefers-color-scheme follows the selected appearance with a per-site override in O10; forced colors and contrast follow the OS; text encoding can be overridden per pane; each engine that ignores one of these is named.

### Profile

#### O13. Profile lifecycle

Today Livery (`src/cookie_custody.rs:29`) and Servo (`src/shell/servo.rs:52`, 2026-10-06 ruling) share state per profile, while Scry (`src/shell/scry/profile_path.rs:10`) and Weld (`src/shell/weld.rs:79`) allocate per-node directories. There is no user-facing profile lifecycle or clear-by-time-range. Under D18, each Turnstone profile gives Livery, Servo, Scry (sharing one backend environment per profile directory) and Weld one shared engine root by default, with per-node isolation kept as an explicit node override and without cross-engine cookie copying. Under D20, portable preferences can opt into personal-fleet sync (excluded from multi-member shared places), while grants, certificate exceptions, cookies and site storage remain device-local.

**Owner:** Turnstone; Inker (engine profile roots and clear commands); engine. **Ruled:** D18, D20.

**Done when:** a user can create, switch, rename, export and delete a profile; panes in a profile share each engine's profile directory by default unless a node opts into per-node isolation; clearing data by time range removes Trail entries, site data and cookies for every engine in that profile, and engines that cannot clear by range are named; syncing graph data and syncing portable personal-profile preferences (chords, origin engine/appearance/blocking overrides) are separate settings, and hardware/trust grants and cookies never leave the device.

#### O14. Content blocking

Built (**Ruled:** D21, and D1 of the [release hardening plan](2026-12-10_release_hardening_plan.md) for lists of dangerous sites). Genet's `filter-lists` crate wraps the matcher, Brave's `adblock`, and its [plan](https://github.com/merely-made/genet/blob/main/design_docs/2026-12-24_filter_lists_plan.md) holds the design. Graphshell's `fetch::FilterLists` keeps the lists on disk, reads their `!#include` parts and asks for each again when it expires. Here:

- **Which lists.** `application/filter_lists.toml` names the lists on offer, by address. Nothing is bundled. The two lists of dangerous sites D1 names (uBlock's badware risks and URLhaus) are on from the start; one against phishing and those against ads and trackers are offered but off, because no ruling sets a default for them. A person can add any list by its address. `ApplicationSettings::filter_lists` (`pandect`) holds only what differs from the offer, and `src/filter_lists.rs` joins the two.
- **Settings** has the section Filter lists (`src/settings_pane/filter_list_controls.rs`): each kind on or off, single lists behind "Choose lists", the rules and the last check of each, updates on or off, "Check now".
- **One filter for every fetch.** `SiteData` puts it in the stores of O24, so page loads, images, styles, frames, favicons, feeds and view source all pass it. The first requests of a run wait up to three seconds for the kept lists.
- **A dangerous page isn't asked for.** Its tile shows `NodeContent::Refused` (`src/app/filtering.rs`, `src/workbench_pane/refused_page.rs`): the address, the list, the rule, "Go back" and "Open it anyway", which counts for that host until Turnstone closes. "Go back" follows the page's own history (a page that a hosted engine left for a dangerous one opens again), and only without one the toolbar's Back. With the map alone in view, where no tile could show the warning, one opens for it. An ad list never stops a page itself, only what the page loads.
- **What was blocked.** The Connection report counts it, and the Inspector lists each address with the list and the rule that named it.
- **Off for a site** is `web.origin_filtering` on the map, from the site record, the Connection report or the palette. The site's open pages load again. Dangerous sites are stopped all the same.
- **Weld, Scry and Servo ask before each request.** `wgpu-weld`, `wgpu-scry` and `wgpu-graft` put it to a host's function, Inker carries that function in `SurfaceSpawnRequest::request_filter`, and `src/shell/page_requests.rs` answers from the same filter, so counts, the Inspector, the switch per site and "Open it anyway" work there too. A dangerous page is stopped before it loads and its tile shows the warning. The Inspector's "Request filter" says what an engine loads without asking.

Not reached:

- **What the hosted engines load without asking:** web sockets in WebView2 and CEF, a shared worker's own requests in WebView2, and in Servo the address a redirect leads to. A page that Servo opens through a redirect is checked once it is there.
- **WKWebView, WebKitGTK and WPE**, which `scrying` has and Turnstone doesn't use yet, never ask. They take a list of rules as JSON (Genet's plan, Phase 3).
- Scripts of mod projects (`src/mod_projects/network.rs`) and the certificate check of an identity (`src/identity_inspection.rs`) fetch outside these stores.
- A frame that goes to another page by itself is judged like a page, so only by the lists of dangerous sites (Genet's plan, Open).
- The space of a blocked picture or frame stays (Genet's plan, Phase 4).
- On the first start with a list, pages load unfiltered until it has arrived.

**Owner:** Turnstone (filter-list settings, per-pane blocked view, O10 toggle); Genet (`netfetcher` hook); Inker (adapter interception and rule-list hooks); engine. **Ruled:** D21.

**Done when:** a user can enable filter lists they choose (list URLs are settings), see what was blocked per pane, and turn blocking off per site from O10; blocking applies in `netfetcher` and on every hosted engine whose adapter exposes request or rule-list filtering, and unfiltered engine paths are reported as such.

#### O15. Forms and text

On 2026-12-04, `dramatis:custody D14(E)` retired `castellan`'s credential manager in favor of KeePassXC and restricted Personae to persona material. Turnstone already links `rfd::FileDialog` (`Cargo.toml:228`) for shell file dialogs, while HTML `<input type="file">` requests, spellcheck, translation and WebAuthn are unbuilt.

**Owner:** Turnstone (shell file picker, spellcheck settings, KeePassXC and OS WebAuthn bridge, translation UI); Genet and Inker (file-input, spellcheck and WebAuthn request forwarding); Mere/Eidetic servitor runtime (local translation servitor); engine. **Ruled:** D22 (OS authenticators/FIDO2 and KeePassXC), D23 (optional local translation servitor or user-configured endpoint).

**Done when:** a file upload request opens an OS file picker on every engine; editable fields are spellchecked against a user-chosen language list; WebAuthn and optional form autofill route to OS platform authenticators/FIDO2 or KeePassXC (configurable in settings) or refuse with a visible reason while leaving Personae untouched; page or selection translation runs through an opt-in local translation servitor or user-configured endpoint URL (off by default) without sending page text to unconfigured remote servers.

#### O16. Network configuration

Built for what Turnstone loads itself. Genet's `genet-wire` holds one choice for every connection of the process, `genet-proxies` reads proxies, proxy scripts and the computer's own settings, and Genet's [network settings plan](https://github.com/merely-made/genet/blob/main/design_docs/2026-12-24_network_settings_plan.md) holds the design. Graphshell's `fetch::network_choice` turns the stored settings into that choice. Here:

- **The settings** are `ApplicationSettings::network` (`pandect`), kept with the profile on this device. `src/network.rs` has the commands, the checks on what is typed and what the section shows, and its `Reach` applies them when Turnstone starts and on each change. From the start the proxy is the computer's own, as in other browsers, and the computer looks up names.
- **Settings** has the section Network (`src/settings_pane/network_controls.rs`): offline mode; the proxy; private name lookup, with the services `application/name_services.toml` offers; and what happens when a proxy script or the name service fails. Then nothing loads, unless the person chose otherwise, because going on without it would show the network what it was meant to hide.
- **A page that couldn't be loaded says why** (`NodeContent::Unreached`, `src/app/not_shown.rs`, `src/workbench_pane/not_shown_page.rs`), and offers to try again, go online or open these settings.
- **Offline** shows what the page cache holds, however old. Pages that waited open once Turnstone is online. `TURNSTONE_OFFLINE` holds it for one run.
- **Web views** load nothing while offline mode is on: the function that answers their requests for O14 (`src/shell/page_requests.rs`) also asks whether the address is in reach. A view keeps the page it shows, and a notice names what wasn't opened.

Not reached:

- **Proxy and name lookup in web views.** No adapter passes them on. Servo reads a proxy from environment variables alone; CEF takes one per request context and WebView2 when it starts. The section names the engines.
- **The small protocols.** Errand's crates open their own connections, without a proxy and with the computer's name lookup. Offline mode does stop them.
- **Places and connections between devices** (`peers` builds) use no proxy, and offline mode doesn't stop them. The shared reader and publishing don't start while it is on.
- **A proxy that asks for a name and a password** ends in the page that says so. D14 has them asked for each time and never kept; that question isn't built.
- **Finding a proxy script by itself** (WPAD) is left out, because anyone on the network could answer.
- A build without the feature `proxy-script` (on by default, it brings Boa) offers no scripts. With it, the program for Linux, built with Servo, is 13.2 MB larger (432.1 MB instead of 418.8).

**Owner:** Turnstone (settings); Genet (`netfetcher`) and Graphshell (`mere-fetch`); Inker and engine.

**Done when:** proxy (none, system, manual, PAC URL), DNS-over-HTTPS resolver and offline mode are settings pane entries stored per profile and applied to `netfetcher`, `mere-fetch` and every engine; an engine that ignores one is named in the pane.

#### O24. Page cache

Built (**Ruled:** D27). Genet's `netfetcher` holds the rules (RFC 9111) and the stores, and its [page cache plan](https://github.com/merely-made/genet/blob/main/design_docs/2026-12-23_page_cache_plan.md) the design. Here:

- **The stores.** `SiteData` (`src/site_data.rs`) opens Graphshell's `fetch::PageCache` in the profile's `page-cache` folder and lends its stores to every fetch: page loads, favicons, feeds, images and styles, and the built-in engine through Inker's `RemoteFetcher::with_context`. When the folder can't be opened, browsing goes on without a cache and Settings says "Page cache: unavailable."
- **The visit decides.** `fetch::Visit` goes with every page load. Opening an address takes a kept answer while it is fresh. Reload asks the site again. Back and Forward take what is kept, however old. View source takes the kept answer too, and asks again when it already shows one.
- **Settings.** `cache.size_mb` (0 to 2,000, 320 by default, 0 turns the cache off), a line with the cookies and megabytes held, and the button. The size is in `pandect`'s `ApplicationSettings::page_cache_mb`, which stays out of the file until it is set.
- **The button** (`Action::ClearSiteData`, also in the palette) empties cookies, the cache, the list of HTTPS-only sites and the HTTP/3 offers.
- **HTTP/3 offers** last as long as the site states. `fetch::NetworkWatch` drops them on a network change, except those a site asks to keep.

Not reached:

- The hosted engines run their own network stacks. The button doesn't empty their cookies and caches, and the pane says so. O10 reaches their cookies site by site, O13 holds the rest.
- Images and styles from another site than the visited one get and set no cookies, as before. `netfetcher` can allow it (`FetchContext::third_party_cookies`); as a setting it belongs to O10.
- The scripted Genet engine shares the cache but gets no session cookies, until a script can no longer read another site's stylesheet (Genet's plan, Open).
- There is no private window. D27 rules memory only for one.

#### O25. Browser extensions

Open (**Ruled:** D29). Nothing is built. On 2027-01-02 uBlock Origin Lite 2027.101.1756, Dark Reader 4.9.138 and Bitwarden 2026.11.3 (the open-source build, not signed in) ran on Windows in a small test host over the unchanged `welding` 0.16.0 (CEF 156.0.31, off-screen, sandbox off) and over a copy of `scrying` 0.9.0 (WebView2 160.0.4443.35) with two lines changed. Pages came from a local server. A run without extensions was the control.

| | Weld | Scry |
|---|---|---|
| All three load and their background scripts run | yes | yes |
| uBlock stops an ad script | yes, except as below | yes |
| Dark Reader darkens the page | yes | yes |
| Popup page opens and paints in a second surface | yes, all three | yes, all three |
| Our request filter set as well | both run; what uBlock stops never reaches ours | the same |
| How they get in | the `load-extension` switch, at start | `AddBrowserExtension`, while running |
| Still there after a restart | the switch is needed each time | yes, with their settings |
| `chrome.tabs.query` lists our pages | no, always empty | yes, each in its own window |
| A page's tab id, once known, works (`tabs.get`, `tabs.sendMessage`, `scripting.executeScript`, badge) | yes | yes |
| `tabs.create` | fails, "No current window" | arrives as `NewWindowRequested` |
| `action.openPopup` | fails | fails |

What that means for a build:

- **A popup doesn't know which page it is for.** It asks for the active tab of its own window. In Weld that is nothing and in Scry it is the popup itself, so uBlock says "not a website". A script run in the popup before its own, answering that one question with the page's tab, made uBlock name the site in both engines. Dark Reader asks from its background script, which that doesn't reach.
- **Weld's empty tab list costs function.** "Off" in Dark Reader's popup changed the open page at once in Scry. In Weld the page changed only after a reload. Bitwarden's autofill wasn't tried.
- **Weld needs a profile on disk.** A surface without `user_data_dir` got no extensions. The switch loads them into every profile on disk, and into CEF's own default one, so each profile runs its own copies.
- **Installing in Weld without a restart isn't solved.** DevTools' `Extensions.loadUnpacked` (behind `enable-unsafe-extension-debugging`) worked, but put the extension in CEF's default profile and not the page's.
- **The first pages of a new Weld profile can load unblocked.** In 3 of 50 runs on a busy machine the ad script still loaded on the second page, with and without our filter. In the one that was followed, every later page was blocked. uBlock's rules are probably still being prepared.
- **Scry needs `AreBrowserExtensionsEnabled`** in the environment options of `setup.rs`, and a call for `AddBrowserExtension`. An extension opens its welcome page at install, which arrives as `NewWindowRequested` on whatever page is open.

Not tried: the sandboxed Weld, Linux and macOS, signing in to Bitwarden, and context menus, side panels, notifications and keyboard commands. Servo and Genet have no extension support to test.

Proposed, not ruled: one extension manager in Turnstone with a contract each engine implements (install, enable, grant, list buttons, open popup), which Genet can fill in gradually. Each engine keeps its own copy of an extension and its data, so a password manager is signed in to once per engine.

**Owner:** Turnstone (the manager, buttons and popups); Inker (the contract across engines); `wgpu-weld` and `wgpu-scry` (loading, tab identity); Genet (its own runtime). **Ruled:** D29.

**Done when:** a person can install, switch off and remove an extension, see what it may reach and open its popup for the page in view, on every engine that can run it, and an engine that can't says so.

### Device

#### O17. Media and devices

Inker already defines `PermissionDescriptor` variants for `Camera`, `Microphone`, `Geolocation`, `PointerLock`, `KeyboardLock` and `DisplayCapture` (`inker/crates/inker/inker/src/surface_engine/permission.rs:12-26`), and Turnstone owns both Stage tiling and auxiliary OS windows on the shared wgpu device (`src/shell/lens/present_native_lens.rs:23`). Ongoing capture indicators, audio indicators, mute, autoplay policy, Picture-in-Picture and OS media-key routing are not yet wired.

**Owner:** Turnstone (indicators, settings, Stage corner tile and auxiliary `lens_windows` PiP); Genet and Inker (forward audio, active-capture, PiP, fullscreen and pointer-lock events); engine. **Ruled:** D24 (in-app corner tile promotable to always-on-top OS lens window).

**Done when:** a pane playing audio shows an indicator and can be muted from its frame; a pane using camera, microphone, screen or location shows an indicator until capture stops; autoplay is a setting with a per-site override in O10; Picture-in-Picture opens a pinned Stage corner tile by default and detaches into an always-on-top auxiliary OS lens window on the shared wgpu device; fullscreen and pointer lock always have an exit the page cannot block; OS media keys reach the last-playing pane.

#### O18. Platform integration

No default-browser registration, protocol handler registration or file associations. External schemes are handled inside the app (U5); the OS cannot hand Turnstone a link.

**Owner:** Turnstone.

**Done when:** on Windows, macOS and Linux, Turnstone can be made the default browser from settings; the OS can open an http(s) link, a file type or a registered scheme in a running Turnstone or a new one; sites can register protocol handlers with consent; each registration can be undone from settings.

### App

#### O19. Pages without a pane

Genet's `genet-scripted-worker` (`genet/components/genet-scripted-worker/Cargo.toml:11`) covers dedicated Web Workers rather than Service Workers, and Inker defines `PermissionDescriptor::Notifications` (`inker/crates/inker/inker/src/surface_engine/permission.rs:16`), while notification delivery, service workers, push, PWA install and web app manifests remain unbuilt. These outlive a pane and run under the resident lifecycle (`src/resident_admission.rs`).

**Owner:** Turnstone (resident lifecycle and OS notification delivery); Genet and Inker (notification and service-worker registration forwarding); engine (service worker and push support). **Ruled:** D6, residents own pages without a pane and PWA install is a resident kind.

**Done when:** a site granted notification permission can show an OS notification while no pane shows it; the user can list and revoke every background registration per site in O10; service workers and installed PWAs run as residents or are reported unsupported per engine.

#### O20. Crashes, memory and cost

Inker already defines `WebSurfaceEvent::ProcessCrashed` (`inker/crates/inker/inker/src/surface_engine/events.rs:314-316`), emitted by `weld-engine` (`welding_0_15/events.rs:11,60`) and `scrying-engine` (`translation/events.rs:56`), and Turnstone (`src/shell/render/shell_import_content_layer.rs:472-478`) retires the failed page with an explicit reload prompt (D9). Servo/Graft process-exit parity, end-to-end crash verification across all three hosted engines, memory-pressure discarding and per-pane costs remain open.

**Owner:** Turnstone; Inker (process-exit and resource-cost events); engine. **Ruled:** D9.

**Done when:** a renderer or helper exit emits `ProcessCrashed` and shows a retired state with explicit reload in that pane, without taking down the host, verified on all three hosted engines; under a user-set memory budget, unseen panes are discarded and restore from session state when shown; a task view lists per-pane CPU, memory and GPU cost where the engine reports it.

#### O21. Updates

Moved 2026-12-10 to [the release hardening plan](2026-12-10_release_hardening_plan.md) (D7).

#### O22. PDF viewing and print

Print stays out of scope (D25). Inker reports `WebSurfaceCapabilities::pdf` (`inker/crates/inker/inker/src/surface_engine/events.rs:183`), and `src/content_classes.rs:17-19` currently registers only `turnstone.web-page`, `turnstone.note` and `turnstone.download`.

**Owner:** Turnstone (`turnstone.pdf` content class and viewer pane); Genet/Inker (PDF response handoff and text/clip extraction). **Ruled:** D25 (built-in `turnstone.pdf` content class; Print stays out).

**Done when:** a PDF reached from any engine or local file opens in the `turnstone.pdf` content class with find, zoom, page navigation and clip support, without depending on an engine's built-in chrome.

### O23. Forks for these scopes (ruled)

**Done when:** closed; all eight forks are recorded as `user_agent_taxonomy` decisions.

- **F1.** Ruled 2026-12-10 as D5: origin node with facets.
- **F2.** Ruled 2026-12-10 as D6: resident lifecycle, PWA install a resident kind.
- **F3.** Ruled 2026-12-10 as D7: own plan ([release hardening](2026-12-10_release_hardening_plan.md)); the malicious-site list question moved with it (`release_hardening D1`).
- **F4.** Ruled 2026-12-12 as D21: built-in filter-list engine across Genet's `netfetcher` and Inker's adapter hooks, configured by user list URLs and O10 toggles; WebExtension compatibility ruled out, and reopened 2027-01-02 as D29.
- **F5.** Ruled 2026-12-12 as D24: pinned Stage corner tile by default, detachable into an always-on-top auxiliary OS `lens_windows` window on the shared wgpu device.
- **F6.** Ruled 2026-12-12 as D22 and D23: WebAuthn/passkeys and autofill route to OS platform authenticators/FIDO2 and KeePassXC per `dramatis:custody D14(E)` (keeping Personae for persona material only); page translation is in scope via an optional local translation servitor or user-configured endpoint URL (off by default).
- **F7.** Ruled 2026-12-12 as D25: built-in `turnstone.pdf` content class in scope across all engines; Print stays out of scope.
- **F8.** Ruled 2026-12-12 as D20: profile state stays local by default, with opt-in personal-fleet sync (excluded from multi-member shared places) for portable preferences (chords, origin engine/appearance/blocking overrides) while grants, cert exceptions and cookies stay device-local.

### Hosted consumer checks (2026-12-12)

- **Input (O3 to O5).** Done when the focused placement alone accepts native text,
  preedit selections preserve Unicode boundaries, cancellation clears composition,
  and the candidate area follows the active window. Distinguish committed text
  from composition, physical keyboard input and accessibility.
- **Presentation (O4).** Done when Weld uses the placement display scale separately
  from page zoom, an unplaced producer is hidden without hiding a lens-only node,
  and a popup widget paints inside its page until dismissed, including on a
  frame without a new main texture. Check shared and direct composition, resize,
  replacement and display changes. Budget mailbox polls independently of redraws.
- **Engine currency (O5).** Check Turnstone against Graft's Servo 0.9 producer,
  with named partial support for wheel modifiers, pointer input and committed text.
  The Graft owner maintains the upstream dependency and demo checks.
- **Browser operations (O6, O10, O20).** Distinguish URL requests from live
  child contexts, host transfers from browser-owned downloads, and an idle
  factory from a live device-bound page. Preserve the origin and node boundaries
  when exercising routing, loss and retry.

## Findings

- 2026-12-12: The Windows Inspector viewer list is collapsed on entry.
  Selecting a hidden radio left the internationalization fixture on Livery.
  Explicitly expanding **Change viewer** made the same assertion reach
  Servo. A missing ANGLE runtime then exposed a separate surfman panic.
  Check the two DLLs both in inventory and before construction.
- 2026-12-12: Servo's dependency graph enabled insertion-order JSON objects.
  The same captured document then produced a different content hash. Inker
  now orders dynamic keys when building new records, leaving old records and
  Turnstone's stored golden cases unchanged. The three failed cases passed
  on the combined build after that correction.

- 2026-12-12: The ordinary Livery route stays unchanged. `web.origin_viewer`
  is keyed by canonical origin on a deterministic facet subject. It is not
  yet the joint permission, storage and site-management view in O10.
  (Built 2026-12-24.)
- 2026-12-12: Weld and Scry both suppress native child creation in their
  current adapters. The shell can offer a web link, not recover the opener
  from a URL. Modified links need intent carried by the link event itself.
- 2026-12-12: PreferGpu can supply CPU bitmap frames; after GPU selection it
  need not retain the CPU paint. Preserve the import error on failure.
  Encoding-compatible sRGB copies are SDR, not HDR presentation. Visible
  direct producers still need a mailbox clock, even when no repaint follows.

- 2026-12-12: The shared renderer in `src/shell/native_composition.rs` binds
  one retained source per appearance. A second ordinary layer with the same
  ID would collide. A form widget belongs inside that source, distinct from
  `NewWindowRequested`. `controller_input.rs` already handles Ctrl-wheel when
  the page offers zoom; forwarding modifiers is not a zoom capability.
- 2026-12-12: `surface_frames/update_welding_frame.rs` performs a cache-visible
  read on each callback paint. Reusing an epoch alone is not a synchronization
  mechanism. Check any optimization for fresh pixels on a reused allocation.
  CPU transfer, HDR/wide-gamut handling, packaged CEF, DevTools
  and genuine producer wakes require separate consumer verification.


- 2026-12-12: Cross-repo audit across `genet`, `inker`, `graphshell`, `mere`
  and `dramatis` found existing library and adapter pieces missed by the
  2026-12-09 `turnstone/src`-only search: `genet/components/netfetcher` owns
  dynamic RFC 6797 HSTS (`src/hsts.rs`), active/passive mixed-content blocking
  and upgrade (`src/fetch/mixed_content.rs`), and `cookie_jar.rs` (while
  `mere-fetch` and `command-packs` live in `graphshell`); Genet also has
  `genet-idb`, `window.localStorage` with a host `StorageProvider` seam
  (`script-runtime-api/platform.rs:372`), dedicated Web Workers
  (`genet-scripted-worker`), and Livery `(prefers-color-scheme)` and
  `(forced-colors)` evaluation (`livery/src/media.rs:534-585`); Inker already
  defines `Cookie`, `CookiesCompleted`, `CookieStoreChanged`, `ProcessCrashed`
  (`inker/src/surface_engine/events.rs:50-111,314-316`) and
  `PermissionDescriptor` (`permission.rs:12-26`), with `ProcessCrashed` wired
  in `weld-engine`, `scrying-engine` and
  `src/shell/render/shell_import_content_layer.rs:472-478`; and
  `dramatis:custody D14(E)` (2026-12-04) retired `castellan`'s credential
  manager in favor of KeePassXC, restricting Personae to persona material.
- 2026-12-13: `App::compass_step` in `src/scope_navigation.rs` supplies the
  presentation and the scope command. A pending page traversal is not a
  depleted page history. The native and web navigation rows already place
  the compass first, but the native mark previously ignored the space
  reserved for trailing controls when choosing whether to hide.
- 2026-12-12: the original compass rendered one arrow for both histories.
  D19 and D26 replace that presentation.

- 2026-11-02: hosted back and forward call the owning `WebSurface` history controls, not Trail (L366-370); ruled in D19 (O8(ii)).
- 2026-11-02: support is recorded at four levels (library API, adapter forwarding, Turnstone consumption, executed consumer evidence); a library capability is not a Turnstone capability (L211-215).
- 2026-11-02: frame counters do not close presentation; pixel review found stale images and blank reopened tiles despite positive counts (L447-450).
- 2026-11-02: `mere-surface-api` (settings and discovery vocabulary) is a different seam from the browser control protocol in Inker's `surface_engine.rs` (L184-188).
- 2026-11-02: resource changes must fan out to current showing surfaces; historical migration effects keep explicit resource endpoints (L468-471).

## Progress

- 2026-12-26: O10 shows and clears what pages with scripts store, and it survives closing Turnstone. The build with `scripted-webgl` had been broken since Genet changed the call that makes a WebGL context; it compiles again.
- 2026-12-25: O16 built for what Turnstone loads itself, with offline mode in the web views too.
- 2026-12-25: O14 reaches Weld, Scry and Servo.
- 2026-12-24: O14 built for the pages Turnstone fetches itself, with the switch per site in O10 and D1's warning page from the [release hardening plan](2026-12-10_release_hardening_plan.md). The hosted engines' own requests are left.
- 2026-12-24: O10 built, except autoplay, content blocking and page storage.
- 2026-12-24: O2 built, with the shared part in Graphshell.
- 2026-12-24: O24 built. Page loads are asked for compressed, share HTTP/3 connections and carry the session's cookies to their own site's images and styles, which they didn't before.
- 2026-12-23: D27 and O24 recorded. Nothing is built.
- 2026-12-13: D26. On the compass, a single left or right chevron steps
  within the page history. An accent double chevron follows Trail; hover or
  focus for its destination. During a surface traversal both directions
  wait for completion. The web map labels its Trail steps too. Placement
  follows Graphshell mere-title-bar D2 including a bottom-docked toolbar.

- 2026-11-02: plan cut from the user-agent taxonomy plan; decisions D1 to D4 recorded. The evidence index and old-to-main hash table are in the receipts file.
- 2026-12-09: added O10 to O22 (origin, profile, device and app scopes) and fork list O23 from the browser anatomy gap review.
- 2026-12-10: D5 recorded (F1: a site is an origin node with facets).
- 2026-12-10: D6 recorded (F2: pages without a pane run as residents).
- 2026-12-10: D7 recorded (F3: O11 and O21 moved to the release hardening plan).
- 2026-12-12: D8 to D16 recorded for origin routes, recovery, link and child admission, download outcomes, Servo 0.9 dependencies, Scry authentication and event delivery.
- 2026-12-12: Turnstone built with `weld,scry,servo` against Graft
  `fb461dd`, Inker `a7a53c5`, Weld `fbc6835` and Scry `002a1c2`. Native
  Windows, disposable profiles, loopback fixtures:
  - `browser_hosted_windows.scn`: Livery to remembered site viewer to Livery,
    script title, one find match, requested zoom 110%, one 26-byte file
    equal to the fixture in the configured folder. Both engines kept the page.
  - `browser_weld_popup_windows.scn`: reviewed the open widget and its
    dismissal, with the document reporting the changed selection. Direct
    CEF launch used a separate distribution. The supplier's sandboxed
    Windows test separately exercised interruption and final bytes.
    A separate Scry click on the selector focused the control but did not
    show an options list in the capture or change the selected value. The
    Weld widget result does not cover WebView2 popups.
  - `browser_decisions_scry_windows.scn`: a 401 reached the one-use prompt
    with the correct authority. Cancel released the request. Denying location
    reached the script's permission-denied callback. This did not submit a
    real login or grant access to a device.
  - `browser_servo_intl_windows.scn`: seven native Intl assertions passed,
    including non-Latin normalization, calendars, segmentation and collation.
    The old process hung after zero live views. Explicit UI-thread shutdown
    after the event loop now returns exit 0. Without the runtime DLLs, the
    same picker left Livery live, with zero Servo views.
  - Graft exercised live-view refusal and rebinding on two Windows devices.
    Turnstone exercised explicit retry in tests. This is not a physical driver
    reset, hardware IME session or macOS/Linux runtime qualification.
  - `browser_hosted_link_windows.scn`: on both Scry and Weld a real
    target-blank click offered **Keep link on Map** and **Open link in a
    new tile**. One producer remained, the server saw no target request.
    The first capture clipped three different engine names from site rows;
    presenting the engine before the origin kept the choices distinct.
- 2026-12-12: The combined consumer exposed two upstream Taffy versions.
  Incipit used 0.15 for split panes while Servo 0.9 uses 0.16. Aligning
  Incipit with Servo applies the existing convergence rule. Genet's two
  active layout consumers use the distinct `genet-taffy` package, already
  on 0.16. The unrelated Genet and Eidetic split revisions in the local
  resolution were consolidated.
- 2026-12-12: D18 to D25 recorded, closing product forks O8(i)-(ii) and F4 to
  F8; O10 to O22 owners and baselines reconciled against `genet`, `inker`,
  `graphshell` and `dramatis`.
- 2026-12-13: Turnstone `3d28ae09` with Graphshell `5e7afcec` resolved
  Incipit and Servo 0.9 to one upstream Taffy 0.16.1. Genet kept
  `genet-taffy` 0.16.2. Incipit passed 164 tests. The three-engine
  Windows library run passed 1,661, with 17 ignored.
  - D17: `python scripts/build_servo_windows.py --features weld,scry`
    staged both DLLs beside `turnstone.exe`. Their SHA-256 hashes matched
    the same invocation's `mozangle` 0.7.1 outputs. All six staging tests
    passed, including rollback after a failed second replacement.
  - The first native run missed both link offers and Weld's selection
    change despite zero process exit codes. Those scenarios passed on
    retry and all six passed in a full repeat with the unchanged binary.
    Check `scenario.done`, not just process exit. Both 26-byte downloads
    matched, neither link offer fetched its target, and Servo passed all
    seven Intl checks and exited. The initial misses remain unexplained.

- 2026-12-30. A hosted `NewWindowRequested` event carries only the URL.
  Even with Open selected, such a request now offers the link actions.
  Block still suppresses the request. The existing checks on the focused
  surface and the destination still apply.

- 2026-12-31. With Open them selected, the focused Genet session can
  supply a child document session, the original request and its window
  identity. The new tile displays that session. Closing it returns to
  the opener only if the child is still selected and the same opener
  session survives. A new admission invalidates the return path.
  In the Linux desktop checks, the parent recognized the cross-site
  reply and showed Welcome. Bole missed the ten-second presentation
  deadline even in isolation with only the script engines and parsers
  optimized. Both engines passed on the same binary with the runtime
  and document packages also optimized. Debug startup remains slow.

- 2026-12-31. With Open them selected separately for the first and
  second sites, a verification tile replied to the sign-in tile and
  closed. Approving access then returned to the original page. Both
  scripted engines completed these steps on the Linux desktop.
  The inspector identifies a blocked opener policy report as Report.
- 2026-12-31. The second site opened a third after the first site
  closed. Both engines still accepted input there after the second
  site closed too. In three Bole runs a presentation missed the
  ten-second deadline before the final check. The later run passed
  on the same binary. The startup cost is still open.
- 2027-01-02. D29 recorded and O25 opened. The test host, its logs and
  screenshots are in `Code/testing/turnstone/2027-01-02-extensions/`.
