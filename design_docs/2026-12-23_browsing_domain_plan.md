# Browsing sessions in the `browsing` domain

**Status (2026-12-24):** B1 to B7 are built and tested. Two test devices of one
person, each with its own store and test vault on one computer, pair and sync a
session over the network code. Nothing here has been tried on screen or on two
real devices. The open questions at the end remain.
Mark accepted the domain name and the fresh start on 2026-12-23, with Turnstone
after Woodshed, Redshank, Hocket and Knot.

**For:** a person's browsing sessions follow them to every paired device through
Djinn. It carries out the Turnstone row of Mere's
[domain adoption plan](https://github.com/merely-made/mere/blob/main/design_docs/mere_docs/implementation_strategy/2026-11-05_domain_adoption_plan.md)
under its D1, D2, D6 and D7.

**Not here:** the save worker, which the
[large graphs plan](2026-12-23_large_graphs_plan.md) carries; cookies, which stay
in the persona's custody; publishing or sharing a session with other people.

## Today

- A session is a folder, `sessions/<uuid>/`. `graph.json` holds the graph and
  `facets.json` its facets. `manifest.json` holds the name, dates and parentage.
- Panes, lens windows, the workbench, the projection score, image bytes, the
  recycle bin and saved sources are separate files or stores in that folder.
- A lock file gives one process the right to write a session.

## What moves and what stays

| Data | Where it goes |
|---|---|
| Session graph: pages, links, visits, notes, tags | the session's graph in `browsing` |
| Session name, creation, parent | a keyed record in the session's graph |
| Trash | Djinn's own session record |
| Recycle bin entries | keyed records beside the graph |
| Retained clips | keyed records, with their bytes stored as bodies fetched on demand |
| Saved sources | the same, fetched in the background while the session is open |
| Scroll position, page scale, chosen viewer | the graph's facets, so reading resumes on another device |
| The map's arrangement (`graphshell.saved-scene`), and whether a page is running (`web.content`) | this device only: two open devices would keep overwriting each other's |
| Unsent form text (`web.form_draft`) | this device only: it can hold passwords and card numbers |
| Cookies, Gemini identities, resident runs, place bindings | this device or persona custody, as now |
| Panes, lens windows, workbench, layout placement | this device only (D7) |
| Page images and bodies over budget | this device only; the page is fetched again |

## Design

### One Djinn session for each Turnstone session

Only sessions started after this lands are shared. Session folders that already
exist stay as they are, on the device that holds them.

Turnstone's own session id stays the local folder name.
`shared-sessions/<id>.json`, beside `sessions/`, records which `browsing` session
it belongs to, with the last graph both sides hold. New and forked sessions get
that file when they are made; a session without one is never sent. A device that
finds a session it does not have makes a folder for it, under the same id, and
lists it like any other.

The recorded graph only moves forward to one this device has saved. When changes
arrive, it stays at what was sent until the next save includes them, so a crash
in between cannot make another device's work look deleted here.

### The local folder stays as a working copy

`graph.json` and `facets.json` keep being written first, by the same code. After
a save lands on disk the same graph goes to a sender thread, which sends the
difference to Djinn. If Djinn is closed or locked, work continues and the
difference is sent when it returns. Turnstone never starts a store of its own
for this: it uses a running Djinn or waits.

Turnstone now declares Djinn's `reservoir` route, which lists the domains by name
and makes one that is missing. A changed declaration needs the owner's yes, so
Djinn asks again the first time.

The validator declares causal history, which is what makes Djinn sync the domain.
The first version (`1ba0bb08`) did not, so its sessions stayed on one device.
Djinn opens a synced domain only when its owner has turned on personal sync with
encryption and named the device. Until then sessions wait here and reading
carries on. A device that already took the first version starts the synced store
empty. Sessions it had shared stay in their folders and stop sending.

The sender looks for changes every three seconds. It is off when
`TURNSTONE_ROOT` points somewhere else, so a test run never reaches a person's
own sessions.

### Which Mere holds the session

The [personal Meres decisions](https://github.com/merely-made/graphshell/blob/main/design_docs/graphshell_docs/implementation_strategy/2027-01-01_personal_meres_plan.md#decisions)
apply here (D2, D3, D11 and D19). **Open Meres and joint tools** opens the
shared viewer on the current page or Map selection. Browsing a different Mere
does not move the open session. **New browsing session here** binds the new
folder before it can upload. **Show browsing sessions here** finds existing
sessions through the same sender without changing its working connection or
sending trash changes. Changing the default affects new work only.
**Open notebook here** asks Knot's provider for its notes. An open editor and
each clip keep their provider, full address and revision independently of the
Map's location.

The sender records the exact persona and Mere in a private
`shared-sessions/<uuid>.mere` file. The working copy checks the address
separately from the shared graph. Returning to an older shared session requires
its existing ID in the original personal partition. If the address or grant
is missing, keep the local folder and wait rather than send to a different
Mere. A queued clip or saved source uses its **originating session** even
after the user switches Maps. Discovery skips a local folder belonging to a
different Mere.

### Saving sends the difference between two graphs

`difference(held, wanted)` in Graphshell's graph crate returns the edits that
turn one graph into the other. Visits needed an edit kind of their own,
`ReplaySetNodeTrails`. Turnstone applies them to a copy and compares it
with the graph it meant to save. A mismatch is an error and sends nothing.

This reads two finished graphs, so it needs neither the behavior journal's
recorder nor the live graph. The save worker can hand over the same snapshot it
writes to disk.

### Large saves

Djinn folds each synced operation once and keeps the result, because replaying
the whole log on every request grew with the session's age. A save over 240 KB
is cut into batches, only where the graph passes the validator. Batches are that
small because sync refused a message over 1 MB, and a change grew about 3.7
times on the wire. Since 2026-12-25 Djinn accepts messages up to 4 MB (Graphshell
78789d6e), so a single value over about 280 KB, which cannot be cut, no longer
stops a domain from syncing; a 512 KB one is tested. Both devices need that
Djinn. Djinn still checks a whole session at each save, and refuses one that
passes 16 MB.

### The recycle bin

There is one bin for a session on all its devices. Each entry is a `bin/<page>`
record holding the page's latest removal, so removing, emptying and the 30-day
limit all reach the other devices. The device's own bin store stays the working
copy. A bin that has not been read yet sends nothing, so opening a session never
looks like emptying its bin. Facets that belong to a device, or are too large,
are left out of the record. A removed page that held a nested world comes back on
another device without that world's contents, because its archive is not shared.

### Clips

A clip's page travels with the graph and names the clip by its hash. After a save,
Turnstone packs each clip the shared copy lacks: its record, its parts and the
private source behind them. Djinn stores the package as a body and the
`clip/<hash>` record refers to it. When a clip is not on this device, opening its
page fetches the package, rebuilds the clip, checks that it has the hash the page
names, and seals it for this device. If the other device cannot be reached, the
page says so.

Records this device only passes on, such as clips, move the recorded graph
forward at once. Otherwise each save would see them as new again.

### Saved sources

A page names each source saved from it by the hash of its annotation record. That
list travels with the graph. Once a source is saved, Turnstone packs the record,
the raw response, the decoded body and, for a kept edition, its files, and the
`source/<hash>` record refers to the package. Only sources sealed by the profile
are shared; the older unsealed kind stays where it is.

Searching saved sources needs their text on the device, so they are not left
until someone opens one. While a session is open and the profile unlocked, the
sources this device lacks are fetched one after another. If the other device
cannot be reached, Turnstone tries again about once a minute. A session that has
not been opened here has none of its sources yet.

An arriving source is checked against the hash the page names and sealed for this
device. The record made on the first device is kept as it is (Eidetic's
`accept_request`): extracting the text again with another version of Fleece could
give it a different hash. Turnstone then files it as this device's own saved
source, so checking, comparing and inspecting it work here too.

When both devices save sources from the same page, the page lists them all.
Nobody is asked, and neither device's source is dropped.

### Combining two devices

Both sides' edits are taken against the graph they last shared.

- Edits to different pages, links or fields are all kept.
- A page removed on one device and changed on the other stays, with the change.
- Visits from both devices are kept and ordered by time.
- When both changed the same field to different values, the later visit or edit
  time decides where there is one. Otherwise the person is asked, with the same
  question the other applications use, and nothing is sent until they answer.
  Scroll position and page scale never ask: this device keeps its own.
- When the session was trashed elsewhere, the local copy stays and stops sending.
  Closing or restoring a session here does the same in Djinn, once it is open.

### The validator

`browsing` gets its own validator, so Djinn stops serving it generically. It
accepts a graph that restores whole and refuses:

- a facet that belongs to one device or to custody (unsent form text, cookies);
- embedded page or image bytes over the budget;
- a clip or bin record whose shape or reference is wrong.

An unknown facet is kept: other applications and later versions may add facets.

## Work

- **B1. Difference between two graphs**, in Graphshell. Done when applying it to
  the first graph gives the second for every kind of edit, and an unchanged
  graph gives none.
- **B2. Combining graphs**, in Graphshell. Done when the rules above hold in
  either order on both devices.
- **B3. The `browsing` crate and validator**, here. Done when Djinn installs it
  and refuses each case above.
- **B4. Several sessions in `domain-store`**: list, create, rename, trash and
  open by id. Done when two sessions are edited without touching each other.
- **B5. Turnstone saves and opens through it**, after the save worker lands.
  Done when sessions survive a restart, work continues with Djinn closed, and
  existing session folders are byte-identical before and after.
- **B6. Bin, clips and saved sources.** Done when a clip kept on one device opens
  on the other after a fetch.
- **B7. Two devices.** Done when a session edited on both, once apart and once
  together, ends the same on each. The test,
  `a_session_edited_on_two_devices_ends_the_same_on_each`, also changes the title
  on both while apart, and fetches a clip after the device that kept it restarts.
  It found that Djinn sealed synced data under each device's own profile name, so
  devices with different names could not read each other (fixed in Graphshell
  `ffa7f67e`).

## Open questions

- A setting to keep new sessions on this device. `ApplicationSettings` lives in
  Mere's `pandect`, so it needs a change there.
- A crash between starting a session in Djinn and recording it here leaves a
  second copy of that session in the list.
- Whether browsing history should have a retention limit once it is on every
  device.
