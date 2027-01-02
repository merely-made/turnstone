# Authoring commands in Turnstone

**Status: native and browser owners integrated, 2027-01-02.** Both paths report notebook completion separately from the reviewed Map link.

## Decisions

Applies [synthesis D125](2026-12-01_graphshell_synthesis_plan.md#decisions)
and the authoring handoff in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-29_common_authoring_plan.md`.
The command and Inspector share owner checks, not DOM admission.
The host owns the live source and destination. Knot owns the write.

- **D1. Compound notebook command (Mark, 2026-12-30).** Applies graphshell:common-authoring D4. “Offer “Clip and link” separately: append the selection, then add a cites relation from the note to the source page. Review both and report each result. (Recommended)”

  Links: area The stack · draws on graphshell:common-authoring D4 · plans authoring-commands · summary Keep the single-owner options and offer a separately reviewed citation link.

- **D2. Partial save (Mark, 2026-12-30).** Applies D1. “Stop. Report exactly what is known, leave the graph step unattempted, and never repeat the insertion automatically. (Recommended)”

  Links: area The stack · draws on authoring-commands D1, graphshell:common-authoring D3 · plans authoring-commands · summary Wait for complete owner evidence before adding the graph relation.

- **D3. Browser destination (Mark, 2027-01-01).** Refines D1 and applies synthesis D69. “Use a browser-local Knot notebook by default, with pinned and one-off notes. Keep the existing desktop pairing route separate. (Recommended)”

  Links: area authoring · amends authoring-commands D1 · draws on graphshell-synthesis D69 · plans authoring-commands · summary Give web clips a browser-local Knot owner distinct from desktop pairing and private graph quotations.

The shared Co-op viewer applies graphshell:personal-meres D6, D7, D22
and D24 from
`repos/graphshell/design_docs/graphshell_docs/implementation_strategy/2027-01-01_personal_meres_plan.md`.
Invite reader to selected items sends the chosen set and the exact epoch
and revision. The owner decides what a participant sees before the graph
leaves the owner process. Earlier invitations retain their session scope.
Sending a title suggestion is a separate request. Only the owner can accept
and save it. Viewing a shared page never adds it to a local tool invocation.

## Phases and done-conditions

- **Web owner.** Use Knot's own source transaction. Freeze the passage,
  showing, note and revision, recheck authorizations and persist the note
  with its citation in private browser storage. Confirm only after reading
  back the installed result. Check pinning, one-off selection, cancellation,
  stale writes, read-only access and restart in the packaged application.
  Only the separately reviewed link can publish a Map relation; check
  that a failed note never reaches that step and that a failed link
  cannot cause another append.

- **Clip and link.** Freeze both targets for review, recheck both before
  starting, then recheck graph authority at commit. Add exactly one
  note-to-source cites edge on confirmed success. Show both results
  on stale, rejected, partial and lost outcomes. Cancel without writing.
- **Typed completion.** Apply graphshell:common-authoring D3 and
  knot-editor:common-authoring D3. Prefer an advertised receipt-bearing
  append and correlate the call, note and installed bytes after a write.
  Exercise lost or mismatched receipts, failed evidence and legacy senders.
- **Command.** Expose a named command independently of the Inspector.
  Freeze the source document, content session and selection before a
  destination prompt. Bind the chosen note and its base separately.
  A one-off choice must not replace the pinned note. Recheck both sides
  immediately before sending. An invocation can submit at most once.
- **Source.** Distinguish focus travel from a named Open that replaces
  documents under Read. Reject the latter, changed selections, a stale
  note and a revoked destination. Preserve the Inspector's visibility
  and DOM checks on its own path.
- **Completion.** Send the native evidence-bearing clip. Confirm the
  destination change before showing success. Exercise citation failure
  after the note saves, with a single insertion and a distinct report.
  Lost confirmation is not permission to repeat a write.
- **Restart.** Close after the normal Map save path. Reopen the same
  session offline without invoking the command. Compare the assertion,
  endpoints and provenance. Reopen the failed-evidence case too: the note
  keeps the passage once and the Map must not acquire a citation.

## Browser owner and review

A local notebook lives in IndexedDB, scoped to the current graph and
persona. Its notes use stable IDs and revisions. Opening a linked note
resolves that ID locally. Only the reviewed Map step adds a reference to
the graph, never the private text or quotation ledger. Open the notebook
from Panes or Read. Closing and reopening a note does not select a new
destination. Choosing once leaves the pin alone.

[The owner](../ports/graphshell/src/web_tree/notebook/owner.rs) loads
the saved bytes. Callers take a snapshot, review a replacement or append
and submit that review once. Knot supplies the edit transaction. Append
uses the same fixed passage, selector, evidence URI and Markdown conversion
as the desktop endpoint. Source offsets describe the installation revision;
later prose edits leave the ledger intact. A changed notebook aborts the
compare-and-write transaction. The note, citations, pin and receipt install
together. Readback matches the entire stored result, including call ID,
note ID, base and installed revisions, content digest and citation count.

The browser command takes the selection in the addressed Read showing,
the current showing for an unbound command or selected Map parts when
invoked there. Never substitute Map parts for a missing bound showing.
Both hosts check the captured source rather than keyboard focus after
a prompt. Graphshell command-surfaces D49 refines D3: when invoked
directly, an exact selection with a pinned note uses the same one-use
owner call without a prompt. A whole-document fallback, ambiguous
selection, passage chosen after invocation, one-off choice, script or
workflow still needs review. The retained Markdown reader supplies
identified parts rather than a drag selection. **Select passage** lets
the user explicitly select one of those parts before invoking the
command. Show that selection until it is cleared or consumed. Closing
the notebook drops it. Check the original showing and part even for a
direct save. Confirmation checks the source again. For
**Clip and link**, the graph revision and endpoints must also still
match. Only a confirmed notebook write allows the pending graph save;
retrying a failed graph save does not resubmit the insertion. Keeping a
quotation privately and sending a one-use desktop review remain separate.

Under command-surfaces D52, **Open note file** creates an unsaved
local draft with a fresh identity. Saving the draft uses the same
revision and receipt path as a newly typed note. Export or save back
writes the displayed revision's Markdown, not the private citation
ledger or the Map. [File actions](../ports/graphshell/web/personal-files.js)
hold the selected handle and bytes for this window only. They compare
the file before opening the writer and before closing, then check the
installed bytes. This detects conflicts, not an atomic filesystem lock
against another program. A reported failure never retries the write.

## Findings

- 2027-01-02. In packaged Chrome a text drag in the Markdown reader
  correctly fell back to the passage picker. Selecting the identified
  part first let the same button request review from Lua or save once
  on a direct press. The script left the pinned note at revision 1;
  the direct command installed revision 2 with one citation. The
  automatic write uses the normal owner receipt. Notebook and graph
  failures, retry of the graph alone, changed source, competing revision,
  restart and a read-only follower were checked separately.
- Chrome file checks supplied private test handles instead of opening an
  OS dialog. They exercised the browser's actual writable streams. After
  a successful save back, an external edit with the same byte count
  survived the next attempt. A separate Markdown export kept the local
  text. The Lua draft acquired zero grants and saved only on request.
  This tests the file path, not platform-specific permission prompts.

- 2027-01-01. Chrome on O-PC exercised the packaged application against
  a supplied Markdown file. IndexedDB readback checked the exact note,
  installation revision, source bytes, digest, citation ranges and
  one-off destination. The pin survived a one-off write. A concurrent
  change refused the reviewed write. Reload retained the note and the
  separate Map reference. Injecting a Map failure exposed a stack trace
  in the notebook. Report that the note saved and offer **Retry Map
  save** using only the pending graph operation. The owner installed
  during a graph edit is temporary. Check the live, directed cites
  assertion against the selected persona when reading back the Map,
  rather than the graph's default writer outside that edit. Tests:
  [reading_controls.py](../ports/graphshell/web/tests/reading_controls.py).
  Evidence: O-PC `Code/testing/turnstone/2027-01-01-web-reading`.

- 2026-12-30. Native [notebook](../src/shell/notebook.rs) persistence
  survived two fresh processes with the source server offline. The
  isolated local session restored the same note-to-page `cites` statement
  ID, assertion time and author. When citation storage failed, the note
  still contained the passage once and neither reopen added a citation.
  Compare the predicate on the resource edge, not navigation between the
  pages. This is a normal local reopen, not crash recovery, personal sync
  or a durability guarantee at command completion.

- 2026-12-30. `src/shell/research_notes.rs` checks Inspector identity and
  destination together. `src/knot_authoring/insert_clip.rs` previously
  turned all errors into rejection, including failures after dispatch.
- 2026-12-30. The palette normally records completion on dispatch. The
  clip command records a redacted, non-repeatable entry and leaves it
  pending instead. Only its own Incipit ticket can finish the write.
  Neither picker text nor an earlier Inspector offer authorizes a clip.
- 2026-12-30. The existing V2 post-save diagnostic is a reason to check
  the original owner, not proof of a write. Compare the target, changed
  base and exact resulting note from `knot::KnotClipAppend`. A mismatch,
  disconnect or unreadable note leaves the result unconfirmed. A verified
  partial save retains its revision. Neither path resends the insertion.
- 2026-12-30. The native two-note check caught a false “unconfirmed”
  result followed by a stale pinned destination. The endpoint assigns
  instance numbers by position. Saving by atomic file replacement can
  reorder the directory. Invoke the offered instance, then take a fresh
  snapshot, discard all old positions, compare the originally disclosed
  address on that endpoint and refresh the open notes.

## Progress

- 2026-12-30. Recorded the command, owner and partial completion checks.
- 2026-12-30. With `authoring`, [two command references](../src/app/notebook.rs)
  name the pinned action (`knot:clip-to-notebook`) and one-off picker
  (`knot:choose-clip-destination`). Both use [one owner route](../src/shell/notebook.rs).
  The picker lists open, writable Knot notes with citation support. Its
  choice lasts for one call. Dismissal cancels that call.
- 2026-12-30. [Named arrangement checks](../src/panes/named/tests/crossings/notebook.rs)
  exercise the source guard used at confirmation. [Owner checks](../src/knot_authoring/tests/notebook.rs)
  block just the citation index, leave the evidence store writable and
  check that the old base cannot append again. The separate command
  surfaces plan owns button placement, press/hold gestures and bindings.
- 2026-12-30. On a native `authoring` build, run
  `node scenarios/run_notebook.mjs TURNSTONE NEW_OUTPUT_FOLDER` with a
  new folder under `Code/testing/turnstone`. The Read scenarios exercise
  both stable command IDs, cancellation, an alternate note, the retained
  pin and the post-save failure. Check the displayed results and the
  actual note bodies and citations. Only Read supplies the command's
  initial source. An ambient Map selection does not authorize a clip.
- 2026-12-30. [Clip and link](../src/shell/notebook/compound.rs)
  (`knot:clip-and-link`) is a separate, redacted command. Review the
  selection, pinned note and direction of the single `cites` statement.
  Mere checks the exact assertion, resource identities, Map revision
  and author before any submission. The graph operation stays unattempted
  while the note write is merely queued. Only a confirmed call can start
  the second check and Map application. The transcript distinguishes Map
  application from durability; normal session persistence follows.
- 2026-12-30. [The receiver](../src/knot_authoring/insert_clip.rs) prefers
  the advertised V3 operation. Require the original address, changed base,
  exact note contents, call nonce and returned revision after the write.
  A successful read-back without the matching receipt can establish that
  the expected passage is present, not which call saved it or that its
  citation survived. Report that separately from a failed read-back.
  In both cases stop. The original two commands still accept older Knot
  endpoints. The compound command requires V3.
- 2026-12-30. The four native [Read scenarios](../scenarios/run_notebook.mjs)
  passed with the command surface changes. The original two still target
  the pinned and one-off destinations. A cancelled review left zero links.
  A confirmed clip wrote one note-to-source citation. Appending a second
  selection kept the first passage located and the graph at one link.
  Blocking citation storage left one append, zero links and two separate
  outcomes. These counts come from the note, private index and held Map
  statements, independently of the transcript. The live assertion check and
  the separate offline reopen finding above test different boundaries.
- 2026-12-30. An accessibility assertion passed even when the old single-line
  review hid the source. Wrap the destination, excerpt and source, as well
  as non-repeatable transcript results. Check both the scenario results
  and captured frames. A successful process exit alone is insufficient.
- 2027-01-01. Applies [personal Meres D8, D16 and D19](https://github.com/merely-made/graphshell/blob/main/design_docs/graphshell_docs/implementation_strategy/2027-01-01_personal_meres_plan.md#decisions).
  [Native offers](../src/knot_authoring/live.rs) belong to the live editor,
  not the saved note. Bind each [notebook](../src/knot_authoring/notebooks.rs)
  and clip to its provider and complete address. The original vault and
  directory routes keep their meanings. Changing the session default never
  redirects an edit. Use the shared Meres pane to launch a joint review.
  [The browser editor](../ports/graphshell/src/web_tree/notebook/joint.rs)
  grants two explicit windows from its own notebook to Graphshell's local
  component worker. The context window is read-only. Check both versions
  and the exact pending draft before release and before applying. The
  receiving editor owns Undo. Saving is a separate command on both surfaces.

- 2027-01-01. The [Co-op panel](../src/graph_coop/controls/live.rs)
  projects a five-row view of the admitted items. Following a person's page,
  sending a cursor and selection, and sending the first visible item are
  separate controls. A changed graph, epoch or lost connection resets those
  choices. Owner and guest traffic uses the existing [worker](../src/graph_coop/worker.rs).

- 2027-01-01. The native suite on macOS ran against published Graphshell
  c0ebd8efe and Knot e98ecb2. The 36 passing tests cover the shared pane,
  selected notebook provider, draft owner, Co-op controls and pending
  writes across workspace changes. Two helper cases run as child processes.
  The packaged Chrome run used both a built-in tool and an imported raw
  component. It confirmed one-use consent, Undo, Redo, explicit Save and a
  competing notebook revision. The separate isolated reviewer also ran
  disconnected and made zero requests after disconnect. These runs did not
  join two physical viewers for a live cursor session.
