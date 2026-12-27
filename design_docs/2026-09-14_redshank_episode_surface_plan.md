# Redshank episode surface: Turnstone as the port's second host

## Shared output, 2026-12-27

The [Hocket integration](archive_docs/2026-12-27/2026-12-27_hocket_audio_plan.md) moves the output
stream to Turnstone. Redshank still owns the episode model and decoder.
Its host mounts the player on first media demand. Offline playback passed.
Turnstone currently supplies output only.

For desktop verification, enable `audio` and use the native dialogs to
open and save a `.hock` file. Listen to an episode and a loop together
on one device stream. Check that the episode continues when the pane
closes.

The full library test build
exceeded the shared memory limit. Dependency boundary checks still have
the same findings as before the integration.

## Embedded text-note retention, 2026-10-20

The [receiver continuation](archive_docs/2026-11-02/2026-10-11_retained_clip_receiver_plan.md) now
qualifies embedded Redshank selected text-note retention through four shipping
macOS phases and eight reviewed captures. The private control has no retention
offer. The selected shareable note survives removal of the original session,
owner model, recording and transfer package, custodian/app restart, onward
receive in an independent profile, removal of that transfer and a second cold
export. Text, source facts and native timing remain equal to the selected
original; acquisition attempts remain zero. The
text-note receipt (`Code/testing/turnstone/receipts/2026-10-20_redshank_text_retention/README.md`)
records the exact source/binary, privacy scan and 36 focused passing cases.

`SetNotePrivacy` now reaches the owner model, rejects another episode's note,
and returns the normal changed outcome for persistence. Its focused regression
checks saved shareability and export revocation. Existing notes are supplied by
an explicit marked typed owner-model fixture. The compact player/capture embed
does not expose the full owner's note/privacy menu, so this is a retention
receipt, not headed note authoring or menu qualification. The broader embedded
audio, microphone, physical and short-tile warning gates below remain separate.
Supplier pins are unchanged.

## Retained voice bodies, 2026-10-11

The [retained clip receiver](archive_docs/2026-11-02/2026-10-11_retained_clip_receiver_plan.md) uses the
existing Redshank preview port and this host's one output runtime for imported
WAV voice-body bytes. Its native receipt (`Code/testing/turnstone/receipts/2026-10-11_retained_clip_receiver/README.md`)
qualifies local playback and fresh-process replay of a synthetic 500 ms PCM
body with acquisition disabled and the original recording unavailable. It does
not close this plan's broader compact episode/audio/physical gates or provide
a microphone. The current receiver adopts Woodshed `d5ea81652e`, Mere `f9fc8d84f6`,
Genet `8063e2861b` and Knot `21e1b0f6` as one typed source graph; the September
adoption below remains its historical receipt.

## Current adoption, 2026-09-29

Turnstone adopts Mere `c55a420dc6`, Genet `6c9452f422`, Knot `6ef4b85d82` and Woodshed
`46659c0279` on one typed surface graph. Its reviewed host changes pass all nine
guarded-host tests within the final 612-test workspace gate, with nine existing
ignores. The locked graph and normal native build pass. The
[adoption receipt](archive_docs/receipts/2026-09-29_shared_diagnostics_gloss_inspector_receipts.md)
records the sealed pins and evidence; it does not qualify embedded audio or
warning reachability in a short tile.

The host now guards saved-note opens against the current loaded representation.
Changed or unavailable fingerprints produce a visible warning and an explicit
approximate-seek choice. Cancellation invalidates pending opens and cannot
deliver a later worker reply to a replacement request. Existing seek controls
retain their behavior. Listener Pause/Duck capture settings are also applied
at capture begin, with the duck released when that capture ends.

Standalone Redshank native receipts qualify its own host. A compact tile,
warning reachability in a short viewport, and audio in a real Turnstone window
remain separate native gates. Turnstone's diagnostic event copy does not yet
observe Redshank worker execution, host acceptance or persistence acknowledgment.

## Original implementation and receipts

**Status (2026-09-14): LANDED, with five named gates.** Turnstone mounts
Redshank's own compact Player/Capture dock as an episode tile, routes podcast
enclosures to it, and projects one library item, its progress, and its timed
notes into the graph. The listening model, its durable store, and the one
Firewheel/CPAL output authority are app-owned and shared by every tile.

This is Phase 7 of the port plan, which lives in the Woodshed repository at
`ports/redshank` and remains the product authority:
`repos/woodshed/design_docs/2026-11-03_listening_annotation_port_plan.md`,
sequenced by `repos/woodshed/design_docs/2026-11-03_redshank_gui_implementation_plan.md`.
The original "Phase 7: Turnstone as second host" and "Pass 2 lanes" → "Lane T"
remain in the whole archived originals at
`woodshed/design_docs/archive_docs/2026-11-03/2026-09-01_listening_annotation_port_plan.md`
and `woodshed/design_docs/archive_docs/2026-11-03/2026-09-13_redshank_gui_implementation_plan.md`. Nothing here restates the port's own design; this
document records only what Turnstone owns.

## The seam

Redshank is consumed as four git dependencies on `woodshed.git`:
`redshank-surfaces`, `redshank-model`, `redshank-playback`, `redshank-storage`.
They live in a nested Cargo workspace (`ports/redshank`) excluded from
woodshed's root workspace; cargo's git source reads packages anywhere in a
repository, honouring `workspace = true` inheritance from the nested root, so
the nesting is a dependency detail rather than a second source. That was
verified directly, against a pushed revision, before the pin was written.

Four new files carry the slice. Existing files are touched at one point
each: `feed.rs` gains the episode projection and the audio judgement,
`content_classes.rs` the two profile-facet schemas, `node_arms.rs` the routing
arm, `feed_arms.rs` the progress tick, `session_lifecycle.rs` the reopen, and
`shell/mod.rs` the registration, the live output, and the runtime's wake.

| File | Owns |
|---|---|
| `src/redshank_episode_surface.rs` | The provider: pane kind `turnstone.redshank-episode`, schema `redshank.episode.v1`, the versioned source payload, and `RedshankDocks` — every mounted dock by library identity. |
| `src/redshank_host.rs` | The ONE Redshank authority: the model, the `JsonDirectoryStore` under `<session_dir>/redshank/`, the `PlaybackRuntime`, the command application, and the compact projection. |
| `src/app/redshank_arms.rs` | What belongs to `App`: enclosure routing, the dock command loop's app half, and the graph projection of an item, its progress, and its notes. |
| `src/shell/events.rs` | `Shell::pump_redshank`, one turn per event batch beside `App::tick`. |

The provider is registered in `Shell::new` beside the Knot document, Sky, and
Distillery providers, and is the fourth independent consumer of the
contributed-surface seam — the first from outside Mere's own workspace. The
descriptor, the stylesheet, and the erased session all come from
`redshank_surfaces::surface_api`; there is no Turnstone copy of the dock.

### Why the surface crate grew a `surface_api` module

`RetainedSurfaceSession` erases the product runner completely, so a host has no
way to reach the dock's state. The dock needs two things crossing that
boundary every frame: the host's projection in, and the listener's commands
out. `redshank-surfaces` therefore publishes a `CompactDock` handle — a shared
projection cell and a shared command queue — and a session that pumps both on
its viewport hook and after every dispatch. `RunnerSurfaceSession` could not
carry it: its action type is `()` (the dock queues commands in its state rather
than bubbling them) and its viewport closure fires only on a size change. The
session is otherwise the same fourteen one-line delegations.

### One decision point for routing

`App::open_address` asks `redshank_episode_for_address` first. A subscribed
feed entry answers with its show, GUID, artwork, and bound graph member; a bare
`audio/mpeg`, `audio/mp4`, `audio/aac`, `.mp3`, `.m4a` or `.aac` address
answers with itself. Anything else falls through to the reader untouched.
`crate::feed::is_podcast_audio` is the only place that judgement is made.

### Derived fields, durable stores

Progress rides the episode member as a `redshank.progress` profile facet and a
note's anchor rides its own node as `redshank.note`, both registered in
`content_classes.rs` so the inspector shows real fields. Neither is durable:
node facets are not written to the session graph, exactly as the built-in
web-page and note facets are not. The durable pair is the Redshank model
(`<session_dir>/redshank/`) and the feed store (`feed_subscriptions.json`),
which between them name the item, its feed and GUID, and the member the feed
bound. `App::reconcile_redshank_fields` re-mints the fields on session
adoption. Re-minted, never repaired.

The note itself is an ordinary graph node at `mere://redshank/note/<id>`,
titled with its anchor in source time, bodied with its text, tagged
`redshank-note`, and related to its episode by `SemanticSubKind::Quotes`. That
node is session-graph truth and survives a restart on its own.

## Done-conditions

| Port plan condition | State |
|---|---|
| Turnstone opens a podcast enclosure through handler routing | **Met.** `opening_an_enclosure_yields_a_redshank_episode_pane`. |
| The port's compact surface appears without a copied Turnstone implementation | **Met.** The descriptor, stylesheet and session are `redshank-surfaces`'; the provider is an adapter. |
| One library item, progress update, and timed note project into the graph and reopen after restart | **Met.** `a_note_and_progress_project_into_the_graph_and_reopen_after_a_restart`, a two-`App` test over one session directory. |
| The embedded path uses Turnstone's existing device and network authorities | **Met 2026-09-22.** The shell hands `RedshankHost::open` a `fetch::Fetch` handle built over the same session stores the page actor uses, and playback streams through it; `ureq` is out of the port. Gate 1 below records how it closed. |
| Standalone and embedded conformance tests run against the same action and snapshot contract | **Met.** `the_dock_emits_the_same_commands_through_turnstones_registry` re-runs `surfaces/src/dock.rs`'s own assertions against a session admitted through `SurfaceProviderRegistry`. |

## Open gates

1. **The fetch path, closed 2026-09-22.** Kept as written for the record; the
   resolution is at the end of the item. `redshank-playback` streamed HTTP(S) ranges itself, with
   `ureq` over `rustls`, inside its own worker thread. Turnstone's network
   authority is `mere-fetch`. This is the one place the embedded path does not
   reuse a Turnstone authority, and the port plan already lists it. The
   alternative is a host-blob source: Turnstone's download lane fetches the
   enclosure to a session-owned blob, the model's `MediaSource::HostBlob`
   names it, and the runtime opens a local file — which needs a blob store
   keyed by enclosure identity, range-aware progressive download so playback
   starts before the file completes, and a cache budget that agrees with
   Redshank's own. Not built; the honest report is that a Redshank tile makes
   its own outbound requests.

   *Researched 2026-09-20, still open.* Lane R3 of
   `mere/design_docs/2026-08-12_family_composition_thesis_brief.md` probed this.
   The host-blob alternative above does not work for a download in flight: a
   blob in the stack's content store has no address until its last byte, so
   streaming stays HTTP ranges and held playback is a separate source. Real
   netfetcher serves Redshank's ranged reads from a blocking thread with this
   persona's cookies, provided the request is sent no-store. Ruled the same
   day: the ranged contract becomes a trait in Mere, Redshank its first consumer,
   and Turnstone fills it from its netfetcher context. Its plan is Mere's.

   *Closed 2026-09-22 (lane T1 of `mere/design_docs/mere_docs/implementation_strategy/2026-09-20_ranged_fetch_plan.md`).*
   Woodshed `dd09538a95` put the port's streaming, downloads and feeds on
   `fetch::Fetch`. `Shell::new` builds the page actor with
   `spawn_fetcher_with` over the process session stores and a blocking
   `NetFetch` over the same stores, and hands that to `RedshankHost::open`;
   the host keeps it so a session reopen streams through the same handle
   (`the_shells_fetch_handle_survives_a_session_reopen`). Episode requests
   now carry the session's cookies and go through its transport seam. What
   remains is not this gate: keying the store set by persona and sharing it
   with the page-image fetcher are that plan's lanes T2 and T3.
2. **No microphone.** Turnstone supplies no capture adapter, so the projection
   keeps `voice_capture_available` false and the dock disables Voice honestly.
   A voice command that arrives anyway is refused in words rather than
   silently dropped.
3. **Pins, resolved 2026-09-15.** The manifest names woodshed `78d52320ac`
   (pushed), mere `9694fbcf5a`, and knot-editor `de05ea952c`, which realigned to
   that Mere so both agree on `mere_surface_api::SurfaceDescriptor` and
   `cambium::RetainedSurfaceSession`. A worktree of this commit with no local
   `.cargo/config.toml` resolved every sibling from GitHub and passed the full
   suite (525 tests), so the machine-local redirect tables used while the
   pins were unpushed are no longer required.
4. **No headed receipt.** Everything above is headless. A tile rendered in a
   real window, with audio, is not yet captured.
5. **Capture ignores the listener's settings** (found 2026-09-26;
   implementation qualified by nine host tests 2026-09-29). The
   standalone host honours `ListenerSettings::capture_playback` on every
   capture: Pause pauses, Duck lowers the one output gain to
   `duck_volume_percent` for the length of the capture, Continue leaves it.
   `RedshankHost`'s `BeginTextNote` freezes the anchor and does nothing to
   playback, so Pause and Duck are silently Continue in the tile. The
   playback commands (`Pause`, `Duck`, `Unduck`) exist on the runtime the host
   already owns; what is missing is the host applying the setting on begin
   and lifting the duck once no capture is open, as the desktop does.

## Verification

Run from inside the repository, so its `.cargo/config.toml` and target
directory apply:

```
cargo test --workspace
cargo clippy --all-targets -- -D warnings
```

`cargo test --workspace`, 2026-09-14: **525 passed, 0 failed, 9 ignored**,
seven of them this slice's.

`cargo clippy --all-targets -- -D warnings` does **not** pass, and did not
before this slice either: it stops with "could not compile `turnstone` (lib)
due to 140 previous errors" and "(lib test) due to 123 previous errors", almost
all unused imports left by `c0fcf36`. Zero of them are in the files this slice
added or the lines it changed — `cargo clippy --all-targets --message-format
short | grep redshank` returns nothing. Clearing that debt is its own slice;
until then the honest gate here is `cargo check --workspace --all-targets`,
whose warning set is unchanged by this work.
