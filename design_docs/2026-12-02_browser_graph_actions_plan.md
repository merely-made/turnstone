# HTML link actions, graph history, and record forms

**Status** Complete. Windows native acceptance passed at Turnstone `b402152f`. The [synthesis plan](2026-12-01_graphshell_synthesis_plan.md) governs keeping a link (D30) and the renderer and action owner for Inspect (D32).

## Decisions

- **D1. Reopen a saved graph revision in its workspace pane (Mark, 2026-12-02).** Mark chose “Restore a saved pane in this workspace.” Save the selected graph domain, session, cursor and digest with the pane. On restore, the workspace uses its existing access to request that exact revision. Show a refusal in the pane if the source cannot supply it or its digest differs. Existing live panes reopen on the live graph.
  Links: area panes · plans graphshell-synthesis P3 · summary the workspace restores the exact saved graph revision in its pane

## Phases and done-conditions

### Open, copy, and keep an HTML link

At 2× scale, right-click a link on a scrolled Genet HTML page. Open in a new tile and Copy link address must resolve the target under the pointer. Keep link on Map must retain the node and edge without opening a tile or fetching the target. Right-clicking adjacent text offers ordinary page commands. Exercise the existing Micron path as a regression control.

### Select a historical graph scene

Select an earlier revision of a journal-backed graph. Its session, cursor, and digest identify the scene. Advance the same graph through another live client and confirm the historical view stays fixed, the live client sees its own change, and an edit against the historical view makes zero writes. Return to Live and see the current scene. Reopen the saved revision in a fresh Turnstone process and check its identity and graph contents.

### Submit an advertised action from Inspect

On both a resident and an invited graph, follow a record in native Inspect and submit a valid form to its owner. Invalid input must produce zero submissions. Change the observed record revision with a draft open, attempt submission and verify the owner receives no write. A fresh form against the current record can complete. Preserve the owner's existing permission and confirmation checks.

### Verify the three actions in native Turnstone

On one build, exercise the HTML pointer actions, open a record form, switch graph revisions, and attempt the stale form. Return to Live for a successful submission. Close the application and reopen the historical scene. Check the actual request and write counts and the visible result. Keep captures in the workspace testing directory.

## Findings

- 2026-12-02. The [hover handler](../src/shell/input/shell_deliver_hover.rs) reads link rectangles from the document appearance. The existing [pointer palette scenario](../scenarios/context_palette.scn) opens a Micron page. Genet's Livery and scripted document adapters already report link rectangles.
- 2026-12-02. Graphshell's `host/crates/graphshell/graphshell-host/src/mere_host_pin.rs` can display a pinned graph and follow the live graph again. The Turnstone [resident worker](../src/resident_graph/worker.rs) receives its scenes through a broker connection. A person's selected revision belongs to that view.
- 2026-12-02. The [resident action form](../src/resident_graph/actions.rs) correlates a submission with the session, target, observed epoch and revision. [Inspect](../src/inspector_view.rs) already displays the followed surface record.

## Progress

- 2026-12-02. The three feature lanes began. Combined native verification follows their integration.
- 2026-12-02. The Windows HTML scenario passed at 2× after scrolling. Copy returned the target URL. Keep recorded the source-to-target hyperlink with zero target requests. Open made one target request in a new tile. Adjacent text and the old link position after navigation opened the ordinary menu. The existing Micron scenario also passed.

## Native acceptance

All four lanes ran against one Turnstone executable (SHA-256 `d2610eb0e98bee0699b9a4015b28521536e871f81dae21e579d1ec2357bcb4c3`). Its recorded resolution uses Graphshell `19b24fb6`, Genet `95b61833` and Mere `f8368923`. The co-op seeder and fixture custodian use Graphshell's example fixes at `e5924822`.

- **HTML.** At 192 DPI, the server saw zero destination requests for Keep and Copy and one GET for Open. The clipboard contained the resolved URL, and the saved graph contained the source-to-target `rel:hyperlink` edge. Adjacent text, the old link position after navigation and the Micron palette also passed.
- **History.** The pane at cursor 3 kept the same record and identical pixels while a second client advanced the journal from cursor 5 to 8. Return to Live showed three records. A fresh process restored the saved session, cursor and digest. Replacing the journal at the same route produced a visible refusal naming the original session.
- **Resident Inspect.** Pinning withdrew the open draft and left the journal and both addresses' access counts unchanged. A fresh Open reported acceptance while the graph pane was covered. The owner's cursor advanced from 5 to 6 and only the selected address gained an access. The Graphshell owner test also sent a write at the pin and a stale write after returning to live. Both were refused.
- **Invited Inspect.** The reader had no Rename control. An editor entered a 4,097-byte title, and then tried a draft after switching to another record and back. Both attempts preserved the owner's cursor, digest, titles and access counts. A fresh Rename advanced the cursor from 6 to 7 and changed the selected record's title. Reconnecting after revocation exposed no Rename control and preserved cursor 7. The dispatch test separately counted zero queued edits for invalid or stale input and one for a valid submission.

The Windows runs used independent owner reads to check durable state. All 11 co-op scenarios passed. The same source passed 55 focused Turnstone tests and 14 kept-source regression tests, including the 50-case W3C JSON-LD HTML manifest. Screenshots, request logs, graph snapshots and drivers are retained under `Code/testing/turnstone/browser-graph-round/`.
