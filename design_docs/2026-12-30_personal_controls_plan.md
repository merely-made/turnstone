# Personal controls and block panes

**Status: native and web integration, 2027-01-02.** Turnstone consumption of
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md`
C6c and C6d (D29–D38). The shared plan owns the rulings.
See [command workspaces](2026-12-31_command_workspaces_plan.md) for
D40–D42, which extend this editor with independent views, target rules,
the live command catalog and local workflows.
[Notebook operations](2026-12-30_authoring_commands_plan.md) own clip
validation and completion. Keep their named commands independent of placement.

## Phases and done-conditions

- **Controls.** Author, reshape, group, duplicate, remove and restore controls.
  Exercise a shared and forked named script without executing previews. Check
  rejections and last-good behavior. Invoke via click, hold, secondary, wheel,
  keyboard and accessibility. Rebind both history controls without losing
  their palette menus. Compare shape boundaries, overflow and cancellation.
- **Blocks.** Search Settings including hidden entries, filter to a pane and
  widen to commands and blocks. Edit in place, reveal context and follow home.
  Use manual placements with saved queries, pins and exclusions. Check draft,
  grant, focus, live membership, persistence and layout reset independently.
- **Integration.** Follow C6c and C6d's positive and negative controls. Compare
  narrow and wide layouts, desktop, web and retained hosts. Distinguish what
  each host admits. Check the notebook routes against the owner's scenarios.

## Findings

- 2026-12-30. `src/settings_pane/view.rs` mounts eight specialized sections
  outside the managed rows. `src/settings_pane/row_commands.rs` already owns
  revision-guarded edits. `src/chrome_view/history_button.rs` initially used
  rectangular hits. `src/app/command_pack_arms.rs` dispatches named Lua commands
  through the pack host; an additional interpreter would bypass that path.

## Progress

- 2026-12-30: Checked ownership with the command, browser and host lanes.

## Implementation

This applies D29–D38 to Turnstone. D32 refines how a gesture in synthesis
D128–D129 opens history, not its destinations, order or double-arrow rule.
C6d changes a view's contents, not the base pane or arrangement in D124–D127.

- **Commands and placements.** Open Customize in Settings or from the
  command catalog. Toolbar placements refer to keyed widgets. A member
  stores action IDs; the personal command host admits local Lua packs,
  checks grants and keeps source outside the placement. Editing a script
  is distinct from invoking it. Removing a placement leaves the definition
  and shortcut available. The command owner still resolves context, grants
  and effects, including the two named Knot operations. History menus are
  named separately from navigation.
- **Shapes.** The toolbar constrains the displayed size, not the saved
  footprint. Painting and hit testing share the same local region function.
  The region, revision and presented rectangle bind a held gesture. Labeled
  overflow keeps displaced actions reachable. The editor preview is inert.
- **Blocks.** Search Settings to edit a result, follow Source, or expand
  a section. Search options exposes filters, views and named queries.
  Save a query on its own or add it to a manual pane. Add to pane is also
  a drag handle: drop it on the desired pane name. Edit pane changes order,
  headings and notes; each placement's text has local Knot editor ranges.
  Layout undo does not replay setting writes. Inspect, Arrange, Memory
  and Places expose their own sections under Find and arrange.
- **Sources.** Index admitted declarations and section aliases, not the
  live values. Resolve defaults through the provider. Bind This pane by
  key and derive membership from the admitted sources. A removed source
  does not widen a saved search. Generated rows never feed the index.
  Keep focused or unsettled setting sessions, including independent
  drafts of duplicate placements. Specialized forms retain their own
  typed controllers and apply routes.
- **Storage.** Per-profile Mere facets keep widget definitions and layout
  separately, with revision checks and a writer guard. Save placement IDs,
  query rules and local annotations. Do not save generated matches,
  clipboard data, document offers, pending actions or host capabilities.

## Verification and boundaries

- X-PC, private X11 display: created a button through Customize, activated
  a wedge, edited an Omnibar result, reset the only Changed from defaults
  match and observed removal only after leaving it. Dragging the result
  created a distinct placement next to the original query. Edited and saved
  a heading and note. Compared 1400 and 735 px windows. Captures are local
  under `Code/testing/turnstone/2026-12-30-controls`.
- The first custom Windows scenario hit the address bar: the scenario
  consumes physical pixels, not layout coordinates. Correcting the target
  exposed a second issue: the contour check itself mixed those units.
  The region now projects the physical point into the layout and retains
  the physical footprint through release. A double-scale regression covers
  pointing, wheel and hold. Linux passed 172 native checks on the integrated
  source, including both scales. The Windows authoring suite passed 179
  checks, including the named notebook and stale-source cases.
- On O-PC the original authoring scenarios passed. Additional runs from
  disposable profiles with a named notebook button on an isolated desktop
  checked the 200% case: hold and dismiss, hold to pick the alternate note,
  then click or use Ctrl+Y for the pin. Both note contents and both exact
  citations matched. The citation-write failure retained a single save.
  These runs used the existing owner harness with local input variants,
  not changes to notebook code or to the original scenarios.
- The native and browser hosts share the retained editors, pane deck,
  query semantics and control geometry. Build the Wasm product from
  `ports/graphshell/web`, which owns the browser configuration.
- This is not qualification of the whole shared command-surfaces plan.
  Buttons use existing command targets and text marks. Arbitrary drawn
  controls, an icon designer and general target authoring are separate.

## Web parity (2026-12-30)

Apply D29–D38 to the retained Turnstone browser workspace. Reuse the
button editor, geometry and indexed views. Never manufacture authority by
aliasing a private browser quotation to the native notebook command.
Done when the application admits its configured Settings pane; its live
settings, forms, saved panes, results, shortcuts, compass, palette and
named Lua commands are operable and restored through the browser profile.
Check desktop and compact sizes, high-DPI targeting, rejection, cancellation,
read-only and stale inputs in the actual Wasm product, and rerun the shared
native tests. Keep the read-only viewer independent of the product.

- `web_tree/personal` binds the shared views to Turnstone's active product,
  not the static graph viewer. Settings follows normal activity admission.
  Inspect, Arrange, Memory and Places project the browser's existing forms;
  their saved searches reference those sections by name. Hiding an entry
  at home does not prevent finding and using it in All settings.
- Omnibar matches titles and addresses by default and shows up to eight
  ordinary suggestions as before. The two device preferences narrow these
  results without changing the explicit destination or protocol owner.
  Map detail, appearance, pane minimums and workspace presentation continue
  to use their original owners and storage.
- The single browser writer saves definitions, named scripts, grants and
  references in one revision-checked IndexedDB record per application and
  persona. Search results, current offers and focused rows are transient.
  A stale, read-only or rejected write leaves the last accepted view intact.
  Undo layout does not undo settings or rewrite shared script source.
- The native filesystem pack host pulls in WASI and native networking.
  The web host uses the same bounded script-didge interpreter with command
  context v1. Each invocation resolves the named definition and checks
  the complete batch against the current catalog and its grants before
  dispatch. D51 supersedes the argument-free restriction. Stop if an offer changes
  mid-batch and report the completed count. A private quotation does not
  supply the notebook owner or a grant to edit one.

**Host parity (2027-01-01).** The web Settings index includes the local
Knot owner, the Read zoom control, Connections, Command packs and Mod
projects. Use the personal commands record for both the grants list and
Lua editing. Both hosts offer New Lua command and Edit from Mod projects.
Save command only writes a definition through the host's existing owner,
checks the prior definition and leaves the toolbar alone. Revoking grants
changes the existing definition; it does not replace references to it.
Display only material published by the current owner. A private graph
quotation, a local Knot note and a paired desktop review are separate
operations. See [command workspaces](2026-12-31_command_workspaces_plan.md)
for split targeting and [authoring commands](2026-12-30_authoring_commands_plan.md)
for the receipt boundary.

**Host decisions (2027-01-02).** Applies Graphshell command-surfaces
D49–D52. A named command requests review even when the equivalent
direct pinned clip could save immediately. A script may supply an
integer percentage to `page:zoom-set`. Both hosts validate the complete
batch before dispatch. Ordinary zoom buttons still take no argument.
Open Lua file imports source into a new draft without grants, placement
or execution. Explicit export or save back uses the saved definition,
not an application pack or its permissions. See the
[host checks](2026-12-31_command_workspaces_plan.md#host-decisions-and-checks-2027-01-02).
Web Settings indexes desktop Engines, Let in, Site data, Network,
Filter lists and Sites as explanations. They are not live fields or
personal placements and do not crowd the default pane.

### Browser checks (2026-12-30)

- The previous package failed at Settings admission. On the updated
  package, Chrome (headless, WebGL2) ran `web/tests/run-personal-controls.py`
  against `turnstone.html` in a disposable profile. It exercised edits to
  hidden settings, pin, exclusion, drag cancellation and copy, all four
  pane editors, a named Lua command, gestures, shortcut, Ctrl+K, history
  rebinding and two distinct wedge hits. Reload retained the placements
  and query. Checked 1440 px, 680 px and 1200 px at double scale. Separate
  keyboard checks activated the focused button by Enter and Shift+F10.
- The Map wheel listener initially swallowed a button gesture. Personal
  controls and the Panes popup now have the same wheel exclusion as other
  overlays. Wait for the workspace writer after a rail switch before
  requesting a menu. The denial case refused the entire two-call script;
  stale and follower cases checked the reason and unchanged record.
- Product and viewer Wasm checks passed. Nine retained-policy tests,
  172 Linux native cases and 187 Windows native cases passed (different
  feature and test selections, including Windows authoring). Evidence:
  `Code/testing/turnstone/2026-12-30-web-controls` on O-PC and X-PC.
  This qualifies the packaged web application locally, not a deployment,
  physical touch, a screen reader session or browser notebook editing.
