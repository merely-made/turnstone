# Commands, personal panes and workflows

**Status: native and web parity integrated, 2027-01-02.** Applies the
Graphshell command surfaces plan C1, C1a, C1b, C2, C6a, C6c–e and C8 to both Turnstone applications.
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

- **Native and web parity, 2027-01-01.** Keep distinct Read targets through
  selection, activation and completion. Restore each showing's own zoom
  in a saved workspace. Place a dial beside a page and in a secondary
  window, preserving the D71 fallback. Compare discovery, execution and
  refusal of host commands, scripts and notebook writes. Exercise both
  hosts, including stale and missing owners, with the packaged browser.

## Findings

- 2027-01-02. The [operation inventory](../src/controls/operations.toml)
  distinguishes the absolute zoom command from the relative buttons by
  its input type. Both hosts check the entire script before dispatch.
  The [browser file bridge](../ports/graphshell/web/personal-files.js)
  keeps the original file and its baseline separate from the saved
  notebook or command. A local save must not advance that baseline.

**2027-01-01, command surfaces C1b.** The two clip commands take the
same kind of argument and return the same receipt. They differ in whether
they request a destination. Neither their owner role nor a familiar menu
caption can substitute for the operation. The
[owner inventory](../src/controls/operations.toml) supplies the names,
including a shorter browser label where the existing menus differ.
The [shared resolver](../src/controls/operations.rs) admits those meanings
before startup-dependent availability checks. The actual note, selection,
showing and pending owner reply stay outside the inventory.

- 2027-01-01. The retained reader already had independent live content
  slots, but the browser projected only the focused slot into Customize.
  It also discarded the resolved target when dispatching. The desktop
  pack runner collected argument bytes which Turnstone ignored. The
  browser rejected those calls. Preserve the resolved source, and
  validate a program's arguments before any call changes state.
- 2027-01-01. An allowed Chrome window reported ready after 10.1 s of
  a 12 s startup deadline. The owner fell back before the mounted
  viewport could present. Measure stalls separately at connection, mount
  and first presentation. Polls, resizes and user input cannot prolong
  the timeout. Load the takeover runtime only when taking over. Chrome
  then presented the dial, forwarded a click to the opener's Read
  showing, displayed 110% and returned the pane on window close.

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
[Notebook writes](2026-12-30_authoring_commands_plan.md) require an
owner receipt. A direct placement may take the exact pinned path under
D49. A script can request a review, never confirm it.

The picker publishes Open, Open beside and Open in new window. Moving
a tab still uses the workspace. On web the existing secondary presenter
handshake and its floating fallback still apply. A saved action does not
grant an operation. Recheck both at the start of a workflow and on each
request. A change to a script or its grants stops a paused workflow.
A script cannot use a workflow as a way to run ungranted commands.

## How the two applications share the work

**Read targets (D41).** Follow Read to track its active document. Each
active inner view also publishes its own address. Use the view identity
and the owner pane, never the split's index or its rectangle. A subject
includes the document and access, so two views of one document can have
different pins. Show the view in the picker and disambiguate pin labels.
The same source supplies a zoom adjustment or a clip. Recheck the live
selection and source session at confirmation. Moving focus leaves a
captured, still-visible source alone.

**Browser zoom (D14).** The toolbar still offers a quick adjustment. A
workspace dial can sit beside Read or transfer to another presenter
under [synthesis D71](2026-12-01_graphshell_synthesis_plan.md#decisions).
An empty dial explains what it needs. The browser's Forme preferences
associate each access with a document and requested percentage. Duplicate
the preference with a view and save subsequent requests independently
through the workspace writer. Keep a restored request distinct from
the reader's 25–500% clamp. A request is not a grant to persist or
reopen a private file. Older records with no zoom entries read at 100%.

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


- 2027-01-01. Chrome's packaged `--parity target` run duplicated a Read
  view. A pinned action set the original to 125% and left its copy at
  110%. A second button addressed the same view, and the local note
  had one matching passage and a verified citation receipt. The
  `dock`, `window` and `blocked` modes checked persistence through reset,
  reload and private-source loss. The detached presenter forwarded an
  actual pointer click. The `settings` mode created an unplaced script,
  found it through search and revoked its grants. On a private Windows
  desktop `personal_script.scn` saved and reopened a definition without
  placing a control. `command_workspaces.scn` passed. The first native
  dial run had offline mode enabled. With its loopback page served,
  `zoom_dial.scn` passed the engine, keyboard, drag and Escape assertions.

- 2027-01-01. Checked the combined command changes in isolation on
  Rust 1.101. The authoring build passed 85 focused Windows tests.
  The workspace editor and retained reader passed 61 including the GPU
  test. The browser passed 12 window and presentation checks and all
  ten packaged Chrome runs (five placement, targeting and Settings
  cases plus controls, bindings, workspaces, reading and refusal).
  After aligning supplier revisions the 85, 61 and five parity cases
  passed again. These are local tests, not a public deployment.
  Evidence: `Code/testing/turnstone/2027-01-01-command-parity` on O-PC.

- 2027-01-02. Integrated D49–D52 with the published C1b resolver and
  migrated dependencies. Verified native and packaged browser paths,
  including independent showings, secondary windows and review refusals.

### Host decisions and checks (2027-01-02)

Applies Graphshell command-surfaces D49–D52. These decisions replace
the four open questions here. They do not merge the host storage models.

- **Clip to notebook.** A direct command on an exact selection and a
  pinned destination may commit once. Verify one revision and one citation
  and check the same gesture through Lua stops for review. A passage
  chosen after the fact, a one-off note and Clip and link require review.
- **Settings.** Keep working forms and the shared section vocabulary.
  Search for proxy or cookies in the browser and find the actual owner
  described, without a pretend proxy or cookie control.
- **Named Lua commands.** Grant `page:zoom-set`, then call
  `command("page:zoom-set", 150)`. The declared input is a whole
  percentage on the existing 17-stop ladder. Invalid or unused inputs
  anywhere in a batch must leave the page unchanged.
- **Files.** Open a text note or Lua source as a new draft. Save locally
  and verify the original file is unchanged. Explicit export writes a
  copy or requests a browser download. Save back requires the chosen
  writable handle and its unchanged baseline. Verify an external edit
  stops the write and both copies survive. The native pack project,
  browser profile, desktop pairing and private Map quotation remain distinct.

**Verification boundary.** The desktop prompt shows the quotation
beside the destination. Browser checks compare the resulting note and
citation, not just the prompt. Joint edits still require separate consent
and Save, support Undo and Redo and reject a competing revision. The
file tests use real browser-private file handles in place of the operating
system picker. They check edits before and during a save, read-back,
permission refusal and the download fallback. These are local checks,
not a deployment. Evidence: `Code/testing/turnstone/2027-01-01-command-parity`
on O-PC.
