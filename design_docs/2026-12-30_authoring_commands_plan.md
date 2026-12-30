# Authoring commands in Turnstone

**Status: implemented, 2026-12-30.** Owner integration for Clip to notebook.

## Decisions

Applies [synthesis D125](2026-12-01_graphshell_synthesis_plan.md#decisions)
and the authoring handoff in
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-29_common_authoring_plan.md`.
The command and Inspector share owner checks, not DOM admission.
The host owns the live source and destination. Knot owns the write.

## Phases and done-conditions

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

## Findings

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
