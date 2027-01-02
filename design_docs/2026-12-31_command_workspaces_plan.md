# Commands, personal panes and workflows

**Status: implemented in Turnstone, 2027-01-01.** Applies the Graphshell command surfaces
plan C1, C1a, C2, C6a, C6c–e and C8 to both Turnstone applications.
The shared plan owns the decisions. Extends [personal controls](2026-12-30_personal_controls_plan.md).

## Phases and done-conditions

- **Catalog.** Give the whole reusable palette stable operation keys, including
  contributed panes and parameterized choices. Keep transient offers subject
  to owner checks. Compare palette, picker, script, shortcut and direct use.
- **Panes.** List personal panes and saved searches in the picker, with
  opt-in rail pins. Open in the base, beside, in a stack or a separate
  window. Persist identity and render the actual group with independent
  member hits and secondary actions. Exercise reload and missing definitions.
- **Targets.** Distinguish following a pane from pinning the subject it
  currently publishes. Display the target. Reject a missing or stale
  target without transferring the command to whatever has focus.
- **Workflows.** Open the dedicated pane from Customize and the palette.
  List, wiring and TOML edit the same versioned definition. Validate types,
  branches, joins and children before dispatch. Check invalid graphs,
  original revisions, traces, replay without effects and portable copies.
- **Integration.** Compare native and packaged browser input, persisted
  results, refused cases, restore and constrained presentation.

- **Browser reader, 2027-01-01.** Apply command surfaces D14 to web
  Read. Use the same 17 stops as native. Reflow the individual showing,
  transform input and accessibility with the page and preserve the
  surrounding chrome and graph camera. Verify the dial preview, release,
  cancellation, command and target binding in packaged Chrome. Exercise
  [the notebook owner](2026-12-30_authoring_commands_plan.md) through the
  same catalog.

## Findings

**2027-01-01, command surfaces C1b.** The two clip commands take the
same kind of argument and return the same receipt. They differ in whether
they request a destination. Neither their owner role nor a familiar menu
caption can substitute for the operation. The
[owner inventory](../src/controls/operations.toml) supplies the names,
including a shorter browser label where the existing menus differ.
The [shared resolver](../src/controls/operations.rs) admits those meanings
before startup-dependent availability checks. The actual note, selection,
showing and pending owner reply stay outside the inventory.

- 2026-12-31. The native palette used labels for commands outside
  `shared_command_id`. The two editors shared markup but not host catalogs.
  In `settings_pane/block_view.rs`, a placed group became primary command
  links. The workspace already owns tab stacks, base identity and transfers.
- The two kept defaults outside the shared catalog disappeared when the
  palette stopped using labels as keys. Migrate the known host labels in
  kept, hidden and recent lists on session adoption. Keep the order, remove
  duplicates and leave provider names alone. A pack's “Reseed layout”
  still resolves independently of the host's “Reseed layout”.

## Command identity and authority

Apply Graphshell command-surfaces D43–D46. Both readers restore a saved
Hest contract for each referenced fixed command and reading, including
group gestures, compass bindings, workflow steps and query pins. Existing
placement IDs remain the keys. Preserve the user's provider rule when
restoring. A definition change, a missing pin or a withdrawal must not
replace the saved operation by a lookalike. Portable workflow copies
check the typed requirements and discard provider pins and cached
explanations. Named scripts, configured panes and other parameterized
commands still require their own live owner. A document showing's
session witness belongs only to the rendered control.

The native palette, Customize, shortcuts and pack requests use
`action::placement_id` and the live command catalog. Shared names keep
their original IDs. Other actions use host keys (for example
`pane:zoom-dial`) or identify their argument. An ephemeral context row
without a reusable key is not an operation to save. The browser's
`web_tree::personal` publishes the current product's operations, rail
and user definitions to the browser catalog. A Read-enabled browser
publishes the page zoom and notebook names with local implementations.
The zoom dial, commands and keyboard share the same 17 stops as native.
The retained reader reflows at the inverse scale, then scales the scene
and accessibility bounds, not the containing window. Pointer positions
and scrolling use the inverse once. A drag targets one showing and
session; a changed target cancels the gesture.
[Notebook writes](2026-12-30_authoring_commands_plan.md) require their
own confirmation. Scripts and placements can request that review, not
confirm it.

The picker publishes Open, Open beside and Open in new window. Moving
a tab still uses the workspace. On web the existing secondary presenter
handshake and its floating fallback still apply. A saved action does not
grant an operation. Recheck both at the start of a workflow and on each
request. A change to a script or its grants stops a paused workflow.
A script cannot use a workflow as a way to run ungranted commands.

## How the two applications share the work

The pane picker lists saved panels, top-level queries and Workflows.
Open takes the base role. Beside, window, ordinary tile moves and rail
drag use the workspace's existing placement rules. The controls library
stores rail membership separately. A pane kind names the definition UUID,
not its title or the index of a query result. A deleted definition has an
unavailable view; neither a reused name nor a neighboring pane can claim it.
An app without Settings does not gain these activities from a saved ID.

A member owns a target rule; a placement points at its group. The editor
previews the target and the label can be a reading. A rendered gesture
carries the layout revision, member, pane, subject and command. On use the
host checks these against the live publishers and current offer. Changing
documents invalidates an outstanding gesture. The next rendering follows
the new document for a following rule. Pin keeps the selected subject.
Map selection belongs to the view. Read on both platforms distinguishes the live
document from a second showing and its independently zoomable session.
A focus-only operation cannot run by moving focus behind the user's back.

Workflows have a command UUID. Save creates a revision; a copy has its own
identity. The list, selectable wiring diagram and TOML edit the same steps.
Each operation has a stable site, typed inputs, optional Boolean arm, and
explicit wait edges. Validation walks the child closure, checks joins and
result types and bounds an activation to 256 expanded steps and 16 nested
calls. Layout coordinates do not order effects. Runs freeze the linked
revisions and input readings. Step, resume and cancel act on a paused run.
The latest twelve completed traces are device-session state; inspection
and replay cannot dispatch. A command reports dispatch, not completion of
a downstream save or user prompt. That remains the operation owner's job.

Export saved package includes the reachable program definitions and names
the required commands. Review recomputes both. Copy remaps every workflow
and shared child once, preserves external references and carries neither
authority nor a run. The receiving application supplies the referenced
commands. This is D28 copy, distinct from installing a provider as a mod.
The portable circuit is a local command program. Spatial triggers, remote
checkpoints and a generic guest runtime remain separate stack work.

## Progress

- 2026-12-31. Confirmed separate owners for VoiceOver and joint authoring.
  Mark chose opt-in rail pins, both target modes and a dedicated workflow pane.

- 2026-12-31. On Windows, 180 focused native tests passed with the
  authoring feature. Coverage includes the complete static palette,
  label migration and colliding pack labels, activity and history menus,
  settings, controls, zoom, target loss and a pinned Map outside focus.
  The workspace cases save, split, restore, request a separate window and
  remove a definition. The circuit cases change a linked child during a
  run and refuse cycles, invalid types, stale activation, changed grants,
  an unknown continuation and a tampered package.
- Packaged Wasm in Chrome, using the personal controls harness in
  `ports/graphshell/web/tests`: `--bindings` placed a two-member group
  in its own pane with a following count and pinned action. Cancellation,
  secondary click, hold, wheel, the second member and reload passed.
  The existing suite exercised scripts and permissions, compact and
  double-scale placement, shortcuts, history, wedges, hidden settings,
  saved queries, independent copies, stale revisions and read-only windows.
- The native `command_workspaces` scenario on a private Windows desktop
  pinned Workflows, selected the wiring view, saved True → Not, ran it and
  opened read-only replay. The saved profile held the pin, revision one
  and both linked steps. Three nonblank captures included the false result.
- 2027-01-01. Chrome's `--workspaces` run opened a named query, switched to a pinned
  panel, stepped through and resumed a workflow, replayed a trace, exported
  and copied the program and reloaded a two-pane split. It exposed two
  identical picker labels after copying. Preserve the authored names and
  show distinguishing IDs only on a collision, including in the catalog.
  The browser rerun checked that the two buttons differ after reload.
- Evidence: O-PC, Code/testing/turnstone/2026-12-31-surfaces. The window
  request is tested in the workspace model; the headed checks cover tabs
  and the browser split. These checks do not qualify physical touch,
  screen readers or deployment to a public site.

- 2027-01-01. `run-personal-controls.py --reading` drove Chrome's packaged
  Read view. A first attempt modified transform zero: the compositor
  rejected the fragment and continued showing the previous page. Keep
  identity at zero and remap the drawing operations instead. The corrected
  100% → 200% drag left the page pixels alone during preview and on
  Escape. Release changed the rendered page while the rail stayed fixed;
  reset restored the original crop. Buttons and shortcuts agreed.
  The retained-content suite passed on O-PC, including the separately
  requested GPU test. The two-showing regression checks that access
  identity, hidden access refusal and fragment identity survive zoom.
  These are Turnstone page steps, independent of browser-window zoom.
- 2027-01-01: Native and web use [the same saved operation checks](../src/controls/operations.rs)
  and owner-published labels for notebook and page actions. Workflow
  copies check the declared requirements before installing an inert copy.
  [Target checks](../src/controls/subjects.rs) distinguish a new showing
  from a focus change. This does not grant a notebook write or revive an
  earlier prompt. The historical `knot:open` placement means
  `turnstone:knot.choose-file` on desktop and `turnstone:knot.show-notebook`
  on the web. A portable copy must identify which; an incompatible host or
  an ambiguous old copy cannot substitute the other action.
- C1b checks on O-PC: the native suite covers contract restoration,
  incompatible imports, per-showing targeting, offer metadata and
  correlated notebook replies. Packaged Chrome exercised the two clip
  commands, the separate Map link, retry after a failed write, read-only
  refusal, saved buttons and queries, gestures and a copied workflow.
  See `Code/testing/graphshell/2027-01-01-p6a`. The 100k-node browser
  measurement there is private P7 verification, separate from this UI.
