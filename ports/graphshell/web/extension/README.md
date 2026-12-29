# Turnstone Companion

The Chromium and Firefox companion runs the Graphshell workspace in Wasm. A
browser-local profile can keep pages and visits. The optional connection to
Djinn uses the `org.mere.graphshell` native-messaging registration.

## Files

| File | Contents |
|---|---|
| `manifest.chromium.json` | MV3 manifest: `background.js` service worker, fixed public `key` |
| `manifest.firefox.json` | MV3 manifest: `capture-model.js` + `background.js` background scripts, add-on id |
| `background.js` | Browser action opens `graph.html`; the local profile record; history and permission listeners; the bounded `storage.local` capture queue; refuses messages from anything but its own pages |
| `graph.html`, `graph.css` | The extension workspace: the shared Graphshell component, the browser-history consent panel and the second-view notice |
| `capture-model.js` | `GraphshellCaptureModel`: default policy, visit sanitization, queue bounds, the ledger's conflict rule |
| `../extension-keep.js` | The **Page text** panel of `graph.html`: the optional access request and refusal, the size limit, kept/failed/omitted counts and browser storage state; hands queued text to the app and acknowledges it on the app's word |
| `page-capture.js` | `GraphshellPageCapture`: the bounded snapshot of one document, its coverage counts, page sanitization and queue bounds |
| `page-worker.js` | `GraphshellPageWorker`: the **Keep this page's links** menu item, the page queue and its delivery, refusals and toolbar feedback |
| `../extension-pages.js` | The **Page links** panel of `graph.html`: the keep button for the page the toolbar was clicked on, the number of linked addresses to draw, counts and the last outcome |
| `../extension-smolweb.js`, `../extension-device.js` | Gemini and Gopher pages: the list of gateways, and reading through this computer's Djinn instead of a gateway. Also asks Djinn to unlock a link made for this person, and to sign a clip |
| `follower-queue.js` | `GraphshellFollowerQueue`: a following view's edit transport on the views channel (send, acknowledge, resend once to a new writer, give up), and the writer's side (in-flight dedupe, no handover mid-edit); `smoke-writer-handover.mjs` runs it |
| `action-form.js` | `GraphshellActionForm`: builds an intent payload from an advertised `input_form` |
| `bridge.html`, `bridge.css`, `bridge.js`, `resource-chunk.js` | The native surface: connects `org.mere.graphshell`, pulls bounded resource chunks, renders identity cards and advertised actions |
| `qualify-keep-content.py` | Headed Chrome qualification of kept page text on a fixture profile: a local test server, the control and its permission, loaded pages, a goal that only page bodies match, and a cold reopen |
| `qualify-page-links.mjs`, `browser-harness.mjs` | Headed Chrome and Firefox qualification of kept page links on a fixture profile: a local test server, the toolbar or menu action, repeated links, exclusions, and a cold offline reopen |
| `qualify-refusals.mjs` | Headed Chrome and Firefox refusals: a private window's page, a declined and an accepted permission prompt (Firefox), and the clipboard while the workspace is in the background (Chrome) |
| `qualify-friend-read.mjs` | Headed Chrome and Firefox qualification of Gemini pages read through a friend's Djinn, on a fixture profile with a local relay and site: the request, wrong and changed permission files, two pages, and withdrawal. Takes Graphshell's built `mere-resident` tests |
| `qualify-smolweb.mjs` | Headed Chrome and Firefox qualification of Gemini and Gopher pages on a fixture profile: local sites read through a failing and a working gateway, links, questions, refusals, Stop, search, and a cold offline reopen. Takes the built `smolweb-gateway` binary from Graphshell |
| `qualify-signed-clips.mjs` | Headed Chrome and Firefox qualification of signed clips: the page in `../clip-page`, a damaged clip, a second host when the first is gone, a rival history, and a cold offline reopen. Takes a folder from `clip-page/build.sh` and the built `sign_test_clip` example |
| `qualify-device-read.mjs` | Headed Chrome and Firefox qualification of this computer's part, with a test Djinn and test people: adding it, reading one public page (the script names the site), a refused private address, a restricted link for this person and one for someone else, words signed here and opened in Turnstone, and Djinn stopping. The words are put in place by the script, because it cannot press the page menu. Needs the native host registered, and built `turnstone`, `djinn` and `coop_fixture_custodian` |
| `qualify-kept-elsewhere.mjs` | Headed Chrome and Firefox qualification of keeping an open clip on a paired computer, then opening its link from there in a second browser profile with its site gone. Needs the `mere-resident` library tests built in Graphshell, which hold the two paired test computers. |
| `qualify-live-tune.mjs` | Headed Chrome and Firefox qualification of a Woodshed tune another computer owns: a change, an ask that came too late, disconnecting, reconnecting, and withdrawal. Start its owner first, `c4_webrtc_host --endpoint woodshed-tune`, built with `tune-peer` |
| `qualify-idle-frames.mjs` | Pictures of an idle graph, checked for black areas |
| `../extension-friend.js`, `../friend-reader/` | Gemini pages read through a friend's Djinn: this browser's key, the request file, the permission files friends send back, and the wasm that reaches them through a relay. The wasm loads only when it is used |
| `smolweb-services.toml` | The gateways, clip hosts (`[[clip_hosts]]` with `name`, `operator` and `endpoint`) and searches the extension starts with; people can edit the list in the workspace |
| `qualify-goal-surface.py` | Headed Chrome qualification of the goal surface and durable tag suggestions on a fixture profile, with a cold reopen and a follower view (reuses the hidden-writer harness) |
| `prepare-extension.ps1`, `prepare-extension.sh` | Assemble one unpacked extension directory |
| `install-native-host.ps1`, `install-native-host.sh` | Register the native host for the current user |
| `native-host.chromium.json.in`, `native-host.firefox.json.in` | Native-host manifest templates; `__GRAPHSHELL_NATIVE_HOST__` is replaced with the binary path |
| `fixtures/capture-conflicts.json` | Visit pairs with the encounter ledger's verdicts, written by `tests/capture_conflict_fixture.rs` |
| `smoke-action-form.mjs`, `smoke-capture-model.mjs`, `smoke-capture-background.mjs`, `smoke-capture-ack.mjs`, `smoke-native-host.mjs`, `smoke-transfer-accept.mjs`, `smoke-resource-chunk.mjs`, `smoke-keep-text.mjs`, `smoke-page-capture.mjs`, `smoke-device-read.mjs` | Node smoke tests |

`prepare-extension` also copies `graph.html`, `graph.css`, `styles.css`,
`loader.js`, `mount.js`, `extension-profile.js`, `extension-keep.js`, `extension-pages.js`, the fonts and their notices
(`IBMPlexSans-Regular.ttf`, `IBMPlexMono-Regular.ttf`, `Newsreader-Regular.ttf`,
`NotoSansMath-Regular.ttf`, `OFL-IBMPlex.txt`, `OFL-Newsreader.txt`, `OFL-NotoSansMath.txt`), the segmenter dictionaries and their
notice (`dictionaries/`, fetched only when reading text needs them), and
`pkg/` from the parent `web/` directory into the destination. `dist/` is
gitignored, so it is the usual destination.

## Local profile

The installed extension is useful without the native host. `background.js`
mints one `graphshell.local-profile/v1` record (`id`, `browser`) in its own
storage; the page passes it to the host, which opens the
`graphshell-local-v1` IndexedDB store with `GraphshellApp::open_local`: the
latest session, or an empty one. Nothing is seeded. Local work and captured
visits are attributed to `graphshell://local-scope/<id>`, not to a Personae
persona, and that scope claims no custody: signing, grants and native
dispatch name the provider they need. `?fixture=` routes keep their own
stores and fixture identity.

One view writes the store at a time, and any other view follows it. A page
takes the `graphshell.local-profile.writer.v1` Web Lock for its lifetime
before reading the queue. A second tab or the side panel then mounts as a
follower (`graphshellViewRole = "follower"`):
- It opens the committed session with `GraphshellApp::observe_local`, which
  writes nothing (no epoch advance, no migration).
- pandect refuses every edit in that host before it runs
  (`SessionError::Observing`).
- It hands no store to documents, panes or retained content.
- It takes no capture.

The writer posts `committed` on the views channel whenever `data-writer-busy`
returns to false. Followers read the store again then, and whenever they are
shown again.

A follower sends **Add an object** and title/tag changes to the writer.
Other storing commands stay disabled with the reason. Its bar,
at the bottom of the page, offers **Show that view** and **Edit here**. The writer
hands over by reloading, only when nothing is being saved or awaiting retry,
and comes back as a follower. The view taking over keeps the lock and remounts
its element as the writer. If the writing view closes, followers allow
3 seconds for a reload before taking the vacant lock on a poll.

If this view takes over while your edit is waiting, it resends the original
request when the writer is ready. A dismissible notice shows each answer.
A changed session or epoch can cause a stale refusal. Check the current
graph before retrying, since the previous writer may already have saved it.
A follower hidden in a background tab catches up when
shown, because hidden tabs run no frames. `graph.html` also opens as the Chrome
side panel and the Firefox sidebar.

Selected objects offer **Copy link**, which writes the exact stored address
(query and fragment kept) to the clipboard in the click and reports refusal
rather than success, and **Open in this browser**, the `browser.attached`
handler: an accepted HTTP(S) open becomes `tabs.create` in this browser. Graph
ids, inline data and browser-internal schemes are not copied as links; other
schemes are not opened.

## Gemini, Gopher and Micron pages

A browser cannot open these sites itself, so something else reads them for it:

- **A gateway.** The ones in `smolweb-services.toml`, or any the person adds.
  Its operator can see which pages are asked for.
- **This computer.** **Read through this computer** asks Djinn, over the native
  messaging registration, to read the page. It puts `device:` first in the list
  of gateways, and the page then says no gateway was used. Djinn reads public
  addresses only, eight at a time.
- **A friend's computer.** For a browser with no Djinn. **Save a request for a
  friend** makes a file with this browser's public key. The friend opens it in
  their Mere window, under **Reading for friends**, and sends back a permission:
  a Dramatis certificate for one action, `fetch` on `/gemini`, for that key and
  that computer, with an end date. The two meet at the friend's relay, which
  carries the pages but cannot read them. The friend's Djinn checks the
  permission on every read, so withdrawing it takes effect at once, and applies
  the friend's own limits (`friend_reading` in its settings).

Each kept page records which of the two read it.

A Micron page is opened by its NomadNet address, the node's 32 hexadecimal
characters and a path, such as `<node>:/page/index.mu`. Reading one needs a
Reticulum connection at the gateway (`reticulum` in its settings) or in Djinn
(`reticulum_address`). Neither has a default, and one without it is passed over.
Links to the same node work. Form fields and request links are shown as text, and
nothing is sent to the node. A friend's permission covers Gemini only.

## Links made for named people

A signed clip or folder can be locked for the people it names. The extension
holds no reader's key. When someone opens such a link, it sends Djinn the file's
lock, which holds none of the content, and gets back the key to that one file.
The file and its key are kept in the workspace, so the link reopens offline.
Where Djinn is not running, or the link names someone else, the page says so.

## Signing words from a page

**Sign these words as a clip**, in the menu for selected words, holds the words
with the page's address and title in `storage.session`. The Companion shows them
with **Sign and keep** and **Discard**, and nothing is signed before that. The
address follows the query-string and excluded-site settings, and private windows
are refused. A clip holds up to 100,000 characters.

Djinn signs with a new unassociated key, so the signature names no profile, and
the key stays in its custody. The Companion checks that the signed clip holds
exactly what it sent before keeping it. Marks in the words are escaped, so they
cannot add links or pictures. If Djinn is stopped, its vault is locked, or it does
not answer in 30 seconds, the words stay with the reason beside them.

**Save its file** in the clip's details downloads the file its link opens. A
`share_page` line at the top of the gateway list names the folder or page the
file goes beside, and copied links then point there.

**Keep on my other computers** leaves a whole, unrestricted clip with each paired
computer that answers, through Djinn, and names those that took it. When a clip's
link has no host that answers, the Companion asks those computers last. A clip
read back is checked like any other. A stranger with the link cannot read from
them.

## Drawing backend

Both packages use WebGPU where the browser offers it, and WebGL2 otherwise.
Firefox 162 can show a WebGPU canvas before its drawing is done, which left
black areas on the Windows test machine, so in Firefox `finished-frames.js`
copies each frame to the canvas once it is finished.
`graph.html?render_backend=webgpu` or `?render_backend=webgl2` chooses one for
that view. `qualify-idle-frames.mjs` looks for black areas. GPU physics needs
WebGPU.

## Identities

| Browser | Extension id |
|---|---|
| Chromium | `oajkkocppbpbmfblepgbiidagliniofd`, derived from the manifest `key` |
| Firefox | `graphshell@mere.systems` |

The same values are `djinn::door::browser_carrier::CHROMIUM_EXTENSION_ID` and
`FIREFOX_EXTENSION_ID`. Set `GRAPHSHELL_EXTENSION_IDS` to a comma-separated
list to add locally built ids; the native host matches each id exactly. Store
release ids can replace the defaults through the installer.

## Permissions

`nativeMessaging`, `storage`, `unlimitedStorage`, `activeTab`, `scripting`,
`contextMenus` and (Chromium) `sidePanel` are installed permissions. `activeTab`
and `scripting` together reach only the tab where the person used the toolbar
button or the menu item, until that tab leaves the page. `unlimitedStorage` keeps the local profile's store without
a persistence prompt. In Firefox it also makes `navigator.storage.persisted()`
true; Chromium still reports false. Elsewhere the mount waits at most 1.5 s for
`persist()`, because Firefox holds that promise until a person answers its
prompt; an unanswered request is reported as unknown. `history`, `tabs`,
and `webNavigation` are optional; the portal's **Enable capture** control
requests `history`. The default policy in `capture-model.js` has `enabled:
false`. Visits are sanitized against the query-string and origin-exclusion
settings before they enter the `storage.local` queue. Consent and those
settings live in the **Browser history** panel of `graph.html`.

Every write to the policy, queue, visit map and observation floor runs in one
serialized order, so a configure or a permission removal cannot overwrite a
visit queued meanwhile. The queue keeps the first visit for each source
identity. A later visit whose source facts differ (address, time, transition,
parent, original microseconds or locality; a title may differ) is refused alone
by the encounter ledger's own rule and counted in `coverage.refused_conflicts`,
never failing the batch. `tests/capture_conflict_fixture.rs` judges visit pairs
with the ledger and holds `fixtures/capture-conflicts.json` equal to its
verdicts; `smoke-capture-model.mjs` replays them through `mergeQueue`.

The Wasm host commits one Muniment batch (the graph document, the `LocalOnly`
AccessRecords, the Eidetic browsing traces and the encounter ledger). Only then
does it write the accepted, dropped and buffered counts to `data-capture-*` on
the Graphshell root and dispatch `graphshell-capture-complete` on the document.
The extension page acknowledges the visits it pulled when that event arrives and
the queue drains. A failed batch dispatches nothing, so its visits stay queued;
redelivery is absorbed as duplicates by the ledger.

Visits also reach a view that stays open. When live visits are admitted,
`background.js` sends `capture.available`. With no view open, the browser
rejects that send and the visits wait for the next open. The writer view then
pulls the queue and hands it to the host as one numbered
`graphshell-capture-batch` event. Only one batch is in flight at a time, and
notices that arrive meanwhile cause one more pull afterwards. The host applies
the batch when no other save holds the graph, and the batch blocks edits and
handover until it lands. It then writes `data-capture-batch` (the number),
`data-capture-batch-error` and the batch's counts, and dispatches
`graphshell-capture-batch-complete`. The page acknowledges only a batch that
committed without error. A failed or malformed batch stays queued for the next
notice or open. A standby view takes no visits. Firefox can refuse a message
that reaches its event page while it suspends ("Receiving end does not exist");
the page retries that error three times and no other.

Capture attribution comes from the `SelectedPersonaRef` and device reference
injected by the composing host, not from the selected vault profile or a
device-roster entry. In the installed extension that is the local profile's
scope and browser.

## Encounter intake

The extension persists a profile-instance and history-generation marker in its
own storage. `capture.status` exposes that source scope for deliberate binding
to a file export; the marker is independent of a Personae vault or persona.
Reconciliation queues every available visit since live remembering was enabled,
retaining referring visit IDs. Worker restart retains the scope and observation
floor. Imports filter individual visits by the selected range; they report
candidate saturation, queue omissions and unknown source completeness.

Eidetic's encounter ledger uses Chartulary/Stemma explicit-parent admission.
Children awaiting missing or outside-range parents remain durable intake, and
the portal reports them as awaiting parents. Resolved visits project actual
document traversals and `BrowserDocumentRelation` evidence with exact source
handles. `MereHost::browser_relations` reads that evidence. The receiving graph's
ledger, access records, traces and graph changes commit in one Muniment batch;
live navigation cursors are not replayed through imported history.

`BrowserVisit::from_imported` joins file exports to the same admission path.
The Firefox exporter requires explicit `--profile-id` and
`--history-generation`, and retains `from_visit` identity and microseconds.
Bind these values deliberately to an extension's source scope when both describe
one history source; a new file/run hash is not a profile identity.

The 2026-10-12 slice has native automated and fresh-process Redb receipts,
Chromium/Firefox API simulations and browser-target compilation. Its native
fixture is synthetic and unsealed. Renewed headed browser/IndexedDB behavior,
tab/document observation, automatic source-generation replacement handling,
whole-input evidence retention, trace source handles, multi-writer admission and
private custody remain open. Forget removes browser encounter/relationship
evidence; the shared resource registry has independent identity ownership.

## Admission

The extension and `graphshell_native_host` hold presentation and connection
state. The selected Personae profile, vault, SSH keys, delegation issuer, and
`SessionHello` signer stay in the Djinn resident.

Installing the native-host manifest pairs one exact extension id with the relay
binary. The relay connects to the per-user device broker, and each connection:

1. receives a fresh native-host challenge;
2. answers with that challenge and a fresh browser nonce;
3. derives a link id from the browser launcher id and both nonces;
4. runs signed `SessionHello` admission over that link;
5. releases the Graphshell request stream after admission accepts.

Native messaging frames are capped at `MAX_NATIVE_MESSAGE_BYTES` (1 MiB). On
Windows the device broker compares the connecting client's process token SID
with its own before reading the broker hello.

SSH-key import is a native-only interaction after admission. The extension
sends the projection session id and selected unlock policy; the picker path,
key bytes, and passphrase stay in the native host, and the extension receives a
public import receipt or a bounded failure reason.

`bridge.html` is the admitted native surface and is linked from the graph
portal as **Open Identity**. An endpoint may advertise a bounded `input_form`;
the bridge renders its labels and choices and serializes the declared schema
with the selected values.

## Firefox signing preflight

History capture and Keep page text use separate browser permission prompts.
The background script queues visits and text in extension storage, and the
workspace writer commits them into this browser profile. Opening a saved
link hands its address to the attached browser's tab API.

Opening **Identity** starts a distinct exchange with local Djinn. It sends
challenge replies and projection requests. Invoking an advertised action
also sends the selected identifiers and bounded form values. The capture
queues do not feed that exchange. **Read through this computer** opens another
exchange, which sends the address of each page it reads. **Sign and keep** sends the
words picked on a page with its address and title. Firefox counts information sent through
native messaging in its data consent policy, so the declaration and opt-in
need to describe the actual native actions. The shared loader also carries
WebRTC, guest adapter and receipt routes. Review which of those routes the
distributed companion exposes before a submission.

Mozilla reviews generated code, including Wasm. Provide the corresponding
source, dependency resolution and reproducible build instructions with a
submission. See [Mozilla's add-on policies](https://extensionworkshop.com/documentation/publish/add-on-policies/)
and [Firefox data consent](https://extensionworkshop.com/documentation/develop/firefox-builtin-data-consent/).

## Building

Build the native-messaging relay and Djinn from Graphshell's `host` workspace.
The extension connects to the registered host name `org.mere.graphshell`.

```text
cargo build --locked -p mere-resident --bin graphshell_native_host --bin djinn
```

Start `djinn` under the platform's resident lifecycle before
opening the extension. On Windows,
[the Djinn installer](https://github.com/merely-made/graphshell/blob/main/host/ports/mere-resident/install-windows.ps1)
performs the reversible standard-agent cutover; it requires the expected live
fingerprint and preserves the previous Personae task.

Generate the Wasm bundle from the default build of `ports/graphshell/web`, and
the physics Worker from its `graphshell-physics-worker` member and the friend
reader from `graphshell-friend-reader` (`cargo build --release`, with clang for
its C code), then prepare an
unpacked extension directory. The Companion runs its graph physics in that
Worker, so drawing does not wait for it. To use a separate release build
without replacing a development bundle, pass `-PackageRoot` pointing to
the generated package directory containing all three modules.

```text
wasm-bindgen /path/to/graphshell_web.wasm --target web \
  --out-dir ../pkg --out-name graphshell_web
wasm-bindgen /path/to/graphshell_physics.wasm --target web \
  --out-dir ../pkg/physics --out-name graphshell_physics
wasm-bindgen /path/to/graphshell_friend.wasm --target web \
  --out-dir ../pkg/friend --out-name graphshell_friend
wasm-opt -Os --all-features ../pkg/friend/graphshell_friend_bg.wasm \
  -o ../pkg/friend/graphshell_friend_bg.wasm
./prepare-extension.ps1 -Browser chromium -Destination ./dist/chromium
./prepare-extension.ps1 -Browser firefox -Destination ./dist/firefox
```

Register the built native host for the current user:

```text
./install-native-host.ps1 -BinaryPath /absolute/path/to/graphshell_native_host.exe
```

## Keep page text

An optional control, off by default and separate from remembering visits (the
**Page text** panel; `keep.*` messages beside `capture.*`). Turning it on asks
the browser for optional access to all sites
(`optional_host_permissions: <all_urls>`); a refusal leaves it off and says so,
and removing that access later turns it off and discards queued text. There are no content scripts and no background fetches: when a tab
finishes loading, `background.js` runs `GraphshellCaptureModel.extractPageText`
in that page with `scripting.executeScript`. It reads the visible text of
`main`/`article` (else the body), skips scripts, styles, navigation, forms,
hidden and embedded content, and returns nothing for a document that is not
HTML. Private windows, an unaccepted scheme and the origins excluded under
**Browser history** are not read. Text is bounded in UTF-8 bytes (32, 128 or
256 KiB per page; `max_bytes`), queued in `storage.local` beside the visit
queue (one pending text per address, 48 pages, 6 MiB; overflow is counted),
and delivered a few pages at a time. The worker never opens IndexedDB. The
writer view passes a delivery to the app, which records each page with
`eidetic::PageTextStore` (`kept_text.rs`); only after it reports the counts is
the delivery acknowledged. A store failure (quota included) is reported in the
panel and the pages stay queued. Forgetting an address also forgets its kept
text. The panel shows kept, unchanged, waiting, failed, omitted, cut-to-size
and skipped counts, the last problem, and the browser's storage use,
quota and persistence state.

## Page links

**Keep this page's links** reads one page once, when the person asks for it: from
the page or toolbar context menu, or with the button in the **Page links** panel
after a click on the toolbar button. It needs no site access beyond `activeTab`
and works with remembering visits and page text both off.

`page-worker.js` runs `GraphshellPageCapture.snapshotDocument` in the page. It
copies the document as it is shown: text, links, headings, ids, languages and
embedded `ld+json` blocks. It preserves RDFa and microdata attributes and
linked `meta` and `link` elements, subject to the same address exclusions.
It leaves out form fields, editable and hidden parts,
scripts, styles, frames and the inside of shadow roots, and it withholds the
address of a link that leads to an excluded origin or carries a sign-in. A
snapshot holds at most 384 Ki characters, 60,000 nodes and 160 levels. Each
omission is counted and shown with the capture. The result is an observed
document, not the response the server sent, and nothing is fetched for it.

A capture is refused for a private window, an excluded address, a document that
is not HTML, a tab that moved to another page meanwhile, and a full queue
(8 pages, 4 MiB). Tightening the privacy settings discards captures that are
still waiting.

The writer view hands the page to the app in the ordinary capture batch.
`src/page_links.rs` checks the policy and size again, reads every link with
Genet Fleece's `extract_link_occurrences`, and commits in one step:

- a record per page (`graphshell/page-links/v1/`) with the snapshot, the base
  address, the coverage and every link with its order, exact address and
  surrounding text;
- an Eidetic `ObservedDocument` capture reference;
- a **links to** relation from the page to each distinct address, asserted by
  this browser's page capture and by nobody else. The panel sets how many
  addresses are drawn (64 at first, 512 at most); all links stay in the record.

Keeping the page again replaces the record and withdraws only the relations this
capture asserted before. Relations and objects made by the person stay.
Forgetting the address deletes the snapshot and withdraws the relations; with
**remove object** it also deletes the objects the capture made, if nothing else
was added to them.

The access inspector lists the links of the selected page in reading order, one
row per occurrence, and the link inspector shows where a link between two
objects was seen. Both read the kept record, so they work offline. Embedded
`ld+json` blocks are kept but not interpreted here.
