# Personal controls and block panes

**Status: native integration, 2026-12-30.** Turnstone consumption of
`graphshell/design_docs/graphshell_docs/implementation_strategy/2026-12-14_command_surfaces_plan.md`
C6c and C6d (D29–D38). The shared plan owns the rulings.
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
- The retained native host owns the live controls. The web product builds
  the portable declarations, query and geometry code via its own Wasm
  configuration. This does not install a native Settings owner or Lua
  pack host in a browser. The standalone root Wasm check lacks the
  web package's getrandom configuration.
- This is not qualification of the whole shared command-surfaces plan.
  Buttons use existing command targets and text marks. Arbitrary drawn
  controls, an icon designer, general target authoring and a standalone
  browser Customize host are separate from this native editor.
