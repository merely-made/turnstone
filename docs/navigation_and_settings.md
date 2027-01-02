# Navigation, Hosted Engines, and Settings

## Browsing with hosted engines

Ordinary HTML opens through Genet's clean-room `genet.livery` lane. For a site
that requires full browser scripts, focus the page, open the command palette,
and search for **Always open** to pick an enabled engine (`scripted-webgl`,
`weld`, `scry`, or `servo`) for that origin.

- Origin choices persist across restarts and cover all paths on the same
  scheme, host, and port (subdomains keep independent settings; **Forget**
  clears the origin rule).
- Per-page viewer selections in the **Inspector** override the origin default
  until cleared with **Use site default for this page**. If a remembered engine
  is not compiled into the current binary, automatic routing applies.
- Right-click a link (or use Shift-click / Ctrl-click where the engine reports
  modifiers) to **Keep link on Map** or **Open link in a new tile**. Popup
  requests carrying only a URL offer the same actions on the focused page
  without preserving a JavaScript opener or popup login state.
- When Scry prompts for **server or proxy** credentials, verify the requesting
  host and port; Turnstone asks per session and does not store proxy logins.
- Weld and Scry route file transfers to the configured Downloads folder and
  report byte counts and completion or interruption in **Downloads**. After GPU
  device loss or a renderer process crash, focus the affected tile and choose
  **Reload**.
- When an address turns out to be a file that Turnstone can't show, the file is saved and gets
  a place of its own on the Map. The tile goes back to the page it showed before. If the file
  is the first thing opened in its tile, the tile says where the file was saved, and an address
  typed there opens next to it.

### What a site learns about where you came from

- A page you open from a link or a form is asked for in the name of the page you were on. The
  site gets what that page's referrer policy allows, and cookies that a site keeps for visits
  from its own pages stay at home when another site sent you.
- An address you type and a page that comes back when Turnstone starts name nobody.
- Going back, going forward, reloading and opening the page again from the Map ask in the same
  name as the first time.
- For a link in a Weld, Scry or Servo page that opens in a new tile, the site learns that
  another site sent you, not which one.

### Windows Servo and CEF staging

To stage ANGLE (`libEGL.dll`, `libGLESv2.dll`) beside `turnstone.exe` for Servo
builds on Windows:

```powershell
python scripts/build_servo_windows.py                       # Servo
python scripts/build_servo_windows.py --features weld,scry  # Servo + CEF + WebView2
```

Pass `--release` for release builds, and rerun after updating Servo. If CEF
ships a different ANGLE build, keep CEF in its own directory and point
`TURNSTONE_CEF_PATH` at it during development launches.

## Navigation bar

The compass sits ahead of the address field. Single Back and Forward chevrons
step through the focused page's history; colored double chevrons step along the
Trail.

- **Keyboard:** **F6** takes the keyboard from the page to the toolbar, then to
  the activity rail, the reading tiles and the pane tabs, and back to the page.
  **Shift+F6** goes the other way round, and **Ctrl+F6** goes straight to the pane
  tabs. In each of them **Tab** and the arrow keys move from button to button,
  **Enter** or **Space** presses one, and **Escape** returns to the page. A pane
  that you open this way takes the keyboard, so **Tab** goes to its first control.
  The down arrow opens a button's menu. In a menu with two columns the up and down
  arrows stay in a column, and left and right go through all of it.
- **Connection report:** click **ⓘ** beside the address (or **Panes →
  Connection report** on a narrow window) to compare page and response origins
  for completed HTTP documents. Hosted webview engines manage their own network
  connections.
- **Web search:** disabled until you select a provider under **Settings → Web
  search** (for script-free search results, select **DuckDuckGo HTML**).
- **Narrow windows:** overflow actions (including Reload, Stop, and **Toolbar
  at bottom / top**) fold into **⋯ (Panes)**. Clicking the collapsed magnifier
  or pressing **Ctrl+L** opens the wider address editor; **!** indicates an
  unencrypted transport.

## History page

Pressing **Ctrl+T** opens the history page in the visible Read pane, or over the workspace when no Read pane is shown, and puts the keyboard in the address bar. Typing an address or search opens a new tile, and pressing **Escape** closes the page without adding a node, visit or tile. While the page is open, other keys and clicks stay on it and do not reach the Map below.

- **Scope:** shows visits across **All sessions** of the active persona from the start, with a switch on the page and in **Settings** to narrow it to **This session**. Trashed sessions, removed pages, pages in the recycle bin and forgotten sites are left out.
- **Sections:** **Last trail** draws the newest path of visits left to right with its branches; **Unfinished** lists pages left partway through in the built-in document and HTML readers, with how far you got and **Done** to clear a row, and opening one returns you to your place; **Keep coming back to** ranks addresses you have visited at least twice across the chosen sessions. Rows from another session also offer **Open that session**.
- **Settings:** under **Settings**, choose whether **Ctrl+T** opens the history page or the address bar alone, switch each of the four parts (address bar, last trail, unfinished and keep coming back to) on or off down to a blank page, and adjust the trail length, list row limit and unfinished threshold. Everything the history page records stays on this computer.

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

## Appearance

- **Theme colours on pages without their own:** applies the active Tabard
  surface and text colors to unstyled HTML and plain text while preserving
  pages that set root or body colors/backgrounds. Turn off for white paper and
  black ink.
- **Reader colours:** independent of web pages; choose **Theme** or **Warm**.
  Gemini and Gopher tiles retain their protocol palettes.

## Map drawing, page cache and sites

**Draw the map on the graphics card** is on, and keeps large maps quick. Turn it
off if the map looks wrong on your computer: the change shows at once. A graphics
card that cannot draw the map this way uses the other way by itself.

**Page cache size in MB** is how much Turnstone keeps on disk of the web pages you
visit, so a second visit is quicker and loads less. It starts at 320. Set it to 0 to
turn the cache off and empty it. What one site loaded is never used for another site.
**Clear website data** empties it, removes all cookies and what pages stored, and signs you
out of websites. Pages in a system web view keep their own. **Reload** always asks the site
again; Back and Forward show the kept copy when there is one.

**Sites** shows what Turnstone keeps for a website and how its pages open. Pick a site
from the list or type its address. **Site settings…** in the Connection report opens the
same place for the page you are on, and so does the command list. There you can choose:

- the engine its pages open with, and their zoom. A page's own choice comes first.
- what happens when its pages ask for a new window: ask you, open it, or block it.
- whether it may use the camera, microphone, location, notifications and the clipboard.
- whether filter lists check its pages. Dangerous sites are stopped all the same.
- which of its cookies stay. Each has a button to remove it.

It also lists what the site's pages stored by themselves, with addresses and sizes.

**Forget this site** clears all of that and the page copies kept for it, and signs you out
there. Its pages stay on the Map. **Put on the map** gives the site a page of its own that
lists its pages on that map. Engine, zoom, new windows and filter lists belong to the map
you set them on. Permissions and cookies count everywhere, and cookies are shared by a
whole domain.

## What pages store

Pages with scripts can keep things on your computer by themselves (localStorage and
IndexedDB). For pages in the engines built into Turnstone:

- each address sees only what it stored itself. A frame from another site gets a separate
  place for every site that shows it.
- an address may keep about 10 MB in localStorage and 2 GB in databases.
- it stays when you close Turnstone, in the folder `page-storage` beside your cookies.
- what a page keeps for its tile only (sessionStorage) stays while you follow links and go
  back in that tile. A new tile starts empty, and closing Turnstone ends it.

**Forget this site** and **Clear website data** remove it, also from pages that are open.
Web views keep what their pages store to themselves.

## Filter lists

**Filter lists** in Settings checks what pages load against lists of addresses, on your
computer. There are two kinds:

- **Dangerous sites** is on. When a page is on one of its lists, Turnstone doesn't open it
  and shows the list and the rule instead. **Go back** returns to the page before. **Open
  it anyway** opens it, and other pages of the same host, until you close Turnstone.
- **Ads and trackers** is off. Turned on, pages load without the pictures, frames and
  other files those lists name.

**Choose lists** shows the lists of a kind. Turn single ones on or off, or add your own by
its address: EasyList, uBlock and hosts files work. **Off** beside a kind turns off all its
lists; **On** turns on the usual ones and the ones you added. Turnstone downloads the lists you
turned on and asks for new versions when they expire. **Keep lists up to date** turns that
off, **Check now** asks at once.

The **Connection report** counts what was blocked on a page and turns the lists off for its
site; the Inspector pane names every blocked address. Pages in a web view (WebView2, CEF
or Servo) follow the same lists. A few things such an engine loads without asking
Turnstone, and **Request filter** in the Inspector names them: web sockets in WebView2 and
CEF, a shared worker's requests in WebView2, and in Servo the address a redirect leads to.

## Network

**Network** in Settings says how Turnstone reaches websites.

**Offline mode** opens only pages that are kept on this computer, however old the copy is.
Any other page says that it isn't kept and has a button to go online. Pages that waited
open by themselves then. What runs on this computer stays reachable. The command list has
**Go offline** and **Go online** too.

**Proxy** follows this computer's own settings from the start. You can also use none, name
one yourself, or give the address of a proxy script:

- Your own can be an HTTP, HTTPS or SOCKS proxy, with another one for https pages and a list
  of addresses to reach without it.
- A script says for each address which proxy to use. When it can't be read, nothing loads,
  unless you choose **Go without a proxy**.

Turnstone keeps no names or passwords of proxies, so one that asks for them can't be used yet.

**Private name lookup** is off from the start. Turned on, Turnstone asks one service for the
addresses of websites, over an encrypted connection, so that your network can't read which
names you look up. Choose one of the services on offer, or add your own by its https address.
Names of your own network, such as `printer` or `nas.local`, are still asked of this computer.
When the service doesn't answer, nothing loads, unless you choose **Ask this computer**. Sites
behind a proxy are looked up by the proxy.

A page that couldn't be loaded says why, and offers what helps: try again, go online, or open
these settings.

Pages in a web view and the small protocols, such as Gemini and Gopher, use neither the proxy
nor the private name lookup. Offline mode holds for them: a web view keeps the page it shows
and loads nothing more.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `TURNSTONE_SCENARIO`, `TURNSTONE_ROOT`, `TURNSTONE_CAPTURE_DIR` | Self-driven `.scn` scenario path, isolated profile directory, and frame output directory |
| `TURNSTONE_GENET_ENGINE` | `bole` or `vano` for Auto-routed scripted Genet pages |
| `TURNSTONE_GPU_NODES` | `off` keeps the map off the graphics card for one run, whatever the setting says |
| `TURNSTONE_OFFLINE` | `1` keeps Turnstone offline for one run, whatever the setting says |
| `TURNSTONE_CLICK_SLOP_PX` | Nonnegative physical-pixel drag threshold on contributed panes (default `4`) |
| `TURNSTONE_ONTOLOGY_DIR` | Directory containing `lens.toml` and local vocabulary packs |
| `TURNSTONE_CATALOGUE_LIFETIME_MS` | Site advertisement lifetime in milliseconds (default 10 min, max 1 hour) |
| `GRAPHSHELL_APP_ENDPOINT` | Djinn endpoint address for the resident answer pane |
| `CEF_PATH`, `TURNSTONE_CEF_PATH` | Existing CEF binary distribution path for `weld` builds and launches |
