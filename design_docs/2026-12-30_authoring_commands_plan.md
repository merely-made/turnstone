# Authoring commands in Turnstone

**Status: implemented, 2026-12-30.** Native notebook commands, typed completion, reviewed Map linking and local session reopen verified.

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

## Phases and done-conditions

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

## Findings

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
