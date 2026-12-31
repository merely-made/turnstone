# Simulation layers for browsing

**Status, 2026-12-31.** P5c adds automatic temporary layers, retention,
camera behavior and inspection. Implementation is pending.
[Graphshell synthesis](2026-12-01_graphshell_synthesis_plan.md) D61,
D65–D68 and D131–D132 record the choices. The record shapes, UI details and solver
integration below describe how to implement them; they are not shipped.

A layer groups appearances of data and gives them common rules for motion.
You can put the pages you are working on in one layer and the references
they cite in another, then let only the citation links pull between them.
You can turn that pull off without removing a single citation. You can also
keep those references still and let your working pages move around them.

“Global” means that all members of the layer inherit its rules wherever
that definition is used. Hiding the layer in one pane must not silently
change another pane’s simulation. A layer is neither an access grant nor a
Mere stratum. A resource, the surface currently browsing it, a row in a
reading and the on-screen body for that row have different identities.

## What is already there

Read against Turnstone `7aa2e354` and its current work, Graphshell
`ac4782b9`, Mere `684a91977`, Cambium `3ffd3cef` and Seiche `a4bf671a`.
Supplier paths name present code, not new dependencies.

| Code | What to keep, and where it stops |
| --- | --- |
| [Runtime pools](../src/app/runtime_pool.rs), [scene save](../src/scene_state.rs) | A graph runtime owns a Canvas. Forme runtimes are keyed by graph and Forme. Pane scopes, viewports and selections are separate. Opening another pane must not step a second copy of a shared arrangement. |
| `graphshell/host/crates/canvas/cartography/src/canvas/`: `ambient/mod.rs`, `nodes.rs`, `frame/render_loop.rs` | One optional ambient simulation advances by 1/60 second per frame. Each of four loaders overwrites it. Its interface advances and paints. It cannot identify a page, bind a rule to data or return a contact. A vector of these would still be wallpaper. |
| `scenograph/crates/scenograph/src/{lib,dynamics}.rs` and Cartography `projection_dynamics.rs` | One optional `DynamicsSlot` per projection. The relationship adapter checks occurrence/instance mappings and refuses grouped dynamics without disclosed inputs. Reuse those checks. Extend the input, rather than inferring hidden groups. |
| `seiche/crates/conatus/seiche/src/`: `catalog/{inputs,algo,composition}.rs`, `spec.rs`, `sift.rs` | “By layer” computes graph depth. A grouped force partitions inputs for outer and inner laws. Neither gives each layer an independent rule or a policy for any pair. The sift mask has 16 kind bits and includes the common node group for node contacts. It cannot express arbitrary isolation. |
| `scenograph/crates/sceno/src/scene.rs`, `scenograph/crates/scenotime/src/pick.rs` | The signed 16-bit paint layer participates in picking. Keep that ordering separate from simulation identity. Raising a page changes neither its peers nor their forces. |

The [synthesis plan](2026-12-01_graphshell_synthesis_plan.md) D41, D52,
D56 and P4 govern worker execution and shared readings. Follow
`scenograph/design_docs/scenograph_docs/implementation_strategy/2026-12-19_scenograph_engine_plan.md`
for ownership: the source supplies admitted records, Graphshell binds graph
semantics, Scenograph compiles presentations, Seiche advances motion, and
Turnstone supplies browsing actions. One host device serves the scene.

## A layer is a resource in the Mere

These records describe kept layers. Temporary layers have no durable
record until the owner accepts Keep or Freeze. A reference is stable across
renaming, reordering and reopening. IDs in the data model are not GPU slots.

```text
LayerSet { id, revision, ordered_layers: [LayerRef], coupling: [Coupling] }
LayerRef { resource, revision }
Layer { id, revision, label, membership, rules, seed }
Membership { source, reading?, include: [MemberRef], exclude: [MemberRef] }
MemberRef = Surface(key) | Resource(iri) | Occurrence(reading, key)
Rules { dynamics: DynamicsSlot, placement, role, channels, boundaries, exceptions }
Coupling { id, from, to, effect, parameters, selector? }
Effect = Contact | Link | Field
```

- Give each layer and set its own IRI. Keep membership and named rules
  queryable from the Mere. A rule names its target layer, effect, parameters,
  units, source references and provenance. Reuse existing typed recipes for
  the numeric details. An attributed assertion of membership does not create
  an ordinary hyperlink or a new visit. Keep the layer definition itself out
  of automatic browsing membership unless selected explicitly.
- A possible storage pattern is `mere_view::query::{read_spec,save_spec}`
  in `graphshell/host/crates/views/mere-view/src/query.rs`: a Resource,
  a versioned validated definition facet, a fresh nonce for creation and an
  expected definition for edits. Project the admitted facts into Mere’s RDF
  query surface from those records. Test that a query for a page’s layers
  and one for a layer’s active rules return the facts Arrange shows. A JSON
  blob accessible only to the renderer would fail that test. Do not persist
  a second editable set of facts in the UI.
- Publish a set revision with its exact layer revisions and couplings.
  Validate all references, finite quantities, units, source scope and
  compatibility before changing the active set. Reject stale writes and
  keep the draft. For multi-record edits, stage immutable revisions and
  publish the manifest conditionally. Undo writes a new revision. Removing
  a layer from a set retires its incident couplings there; it does not
  delete the underlying data or the layer from other sets.
- A saved scene binds a set reference, its revision policy and any explicit
  pins. The current `SavedSceneV3` Rust type uses the
  `graphshell.saved-scene/v4` facet (`mere/crates/system/pandect/src/saved_scene.rs`).
  The existing `DynamicsSpec` wire reader denies unknown fields. Extend the
  scene binding deliberately rather than appending unknown layer keys to
  the dynamics object. Unlayered scenes retain their existing motion.
  Preserve unreadable or newer records. A missing definition must remain
  identifiable instead of opening the active graph in its place.

## How it would feel in Turnstone

In [Arrange](../src/arrange_pane.rs), choose **Layers**. Each row identifies
the source and count, with separate controls for visibility, picking and
motion. Choosing a row scopes the existing law, speed, grouping, field and
seed controls to that layer. Two laws mixed inside one layer are still one
layer. Dragging a row changes draw order, not its law. **Show only this
layer** is a pane-local way to look through a crowded map, not a change
to the graph or a reason to recompute everyone’s positions.

For a selected layer, **Interactions** lists the other layers it affects and
those that affect it. Add a row by naming the other layer and the effect.
Describe the result in words, for example “Working pages keep clear of
Reading list” or “Only citation links pull in both directions”. The common
case needs a short list. A grid can summarize a dense set without requiring
someone with 33 layers to fill in 528 pairs. Show inherited settings and
the scope of a change before applying it to other uses of the layer.

Preview every edit to a layer's membership, rules or couplings before it is
published, under D2 of
[the connections and preview plan](2026-12-22_connections_and_preview_plan.md#seeing-the-result-first).
Beside the pending rule, say what it would select and where it applies, for
example “14 pages would join Reading list, 2 would leave. Used by Map and
Field notes”. Outline those pages on the Map with a mark distinct from
selection, pins and the current page. Compute the counts with the evaluator
that will publish the revision, over admitted members only. For a coupling,
name both layers, the effect, its direction and the cost estimate. A preview
runs no shared simulation and moves no body. Cancelling publishes no revision
and leaves positions, pins and motion as they were. Refuse to publish a
preview computed against an older set revision.

A page’s **Layers** action answers two questions: “Why is this here?” and
“What is moving it?” The first traces the source row and manual edits.
The second reports the active law, pin or boundary and contributing
layers, with the frame and rule revisions that supplied them. A selected
body may have a measured force, an estimate, or only an applicable rule.
Label those differently. Do not invent a per-body force from a recipe.

For a reading shared with Table, sorting moves the rows in Table. On the
map, a layer can explicitly use that order for placement, for instance
as the slots of a compact Forme. A free-moving layer can follow the same
reading without giving up its positions. Filtering changes the members in
both; collapsing the Forme changes only the occupied area. The folded
stack keeps the reading and its expansion state, not a new collection of
copied pages. Expanding it restores the cells and updates the boundary in
the same tick. A pinned nonmember inside the boundary is a visible
constraint conflict, not permission to silently unpin it.

## Seeing and connecting layers

**Refinement under D65–D68 and Graphshell dynamics-grammar D4–D5.**
A saved layer is a queryable resource in a Mere. A body in a layer is one
showing of a subject. Two arrangements can therefore preserve different
positions for the same page. A layer is independent of a storage
partition, an access grant and a pane's drawing order.

In **Arrange → Layers**, **All** shows every admitted layer in the
current set. Select several rows to isolate those layers in this pane
or choose a single layer. Another pane may keep a different selection.
When marks coincide, inspection lists their layer, mapping and source.
Selecting the page can reveal related showings. Moving one still
addresses its own body. Allow an overlaid view and adjacent views with
independent scales. The label and unit for each axis belong to the
mapping that supplies it.

Keep four controls independent.

| Control | Example | Scope |
| --- | --- | --- |
| Visibility and picking | Show Date and Source together, pick only Date | Pane and view |
| Data | Feed the cited pages from Date into a Sources reading | Directed identity projection between admitted inputs |
| Filter | Restrict Source to matches from Date, or use a local filter on Source only | Named predicate or matched keys, with a declared target |
| Physics | Sample Date's density from Source while leaving contact and springs off | D67 per pair and effect |

**Illustrative binding model.** Keep the list of visible layers in
view state. Use the existing program wires for data and filter crossings.
A directed binding identifies sender and receiver layer revisions,
published port, payload kind, join key, scope, any frame conversion
and mode of delivery. A local filter needs no outbound binding.
A shared predicate applies separately to each layer's own candidates.
A shared result restricts the receiving candidates by matched identities.
A data projection can instead create new local occurrences. In each
case show the direction and give the result a path back to its owner.

For example, Date and Source both contain Tides. Date also contains
Harbor. Source also contains Pilot. A filter for unread pages on Date
matches Tides. Pilot is also unread. A local filter leaves Source alone.
Sharing the predicate keeps Tides and Pilot in Source. Sharing the
matched page IDs keeps only Tides. Forwarding the Harbor page as data
can introduce a new Source row. Filtering alone cannot. None of those
connections also enables contact.

Visibility changes leave active inputs and outputs intact. A reading
that explicitly follows the visible set must identify that dependency
and participate in cycle checks. Two marks coinciding on screen do not
share local field samples across isolated layers. Crossing a field
requires a named effect with a compatible spatial frame. Crossing a
filter by page identity does not require physical alignment. Preserve
the full occurrence identity when requested. Never match two local
body indices from different layers merely because their numbers agree.

Preview and validate crossings under the existing layer and program
owners. Scope every input before evaluating a joint product. After
revocation, withdraw derived matches, live forces, histories and
stale worker results even if the sending layer was hidden. A missing
or incomplete input cannot establish a negative filter match.

## Temporary layers on Map

**D131 and D132.** Apply Graphshell dynamics-grammar D8 at each accepted
sample. The [Map walkthrough](2026-12-01_graphshell_synthesis_plan.md#p5c-navigate-and-inspect-layers)
describes the commands. A generated layer has a local runtime identity
until kept. Do not mint a resource, share a layer definition or create
a workspace visit for a passing conflict.

### View and selection

Proposed pane state, illustrative only.

```text
MapView = (visible layer refs, picking scope, active layer, camera,
           selected subject, preferred occurrence, comparison peer?)
Return  = (pane, prior MapView, initiating control, binding generation)
Trace   = (direction, layer ref, occurrence?, binding ID, sample, path)
```

1. Resolve the selected showing against the presented frame. Record its
   reference point in the pane. First match the original occurrence
   lineage in the destination, then a unique permitted showing of the
   same page. For multiple matches prefer an explicitly selected
   counterpart. Otherwise retain the camera and offer the candidates.
   Never use title, URL, drawing order or nearest body as a substitute.
2. Preserve zoom and orientation. Translate the target camera by the
   difference between the old screen point and the newly projected
   target point. For example, Pilot at pixel 320 would appear at 470.
   Offset the projection by −150 pixels. Neither world position changes.
   Test the result in both directions. In side-by-side panes use the
   corresponding fractional content position for initial alignment.
   Respect camera limits and report clamping. Skip travel animation
   under reduced motion.
3. If the page is absent, preserve the camera and remember the source
   selection for return. An empty target stays empty. Revoke inaccessible
   subjects immediately. Keep the camera still during subsequent motion
   unless a separate tracking mode is enabled. Preview captures one
   return point and restores it on cancel. Reject stale camera replies
   after a more recent user gesture.
4. If the active temporary layer retires, return through its originating
   occurrence or the surviving visible parent. Reconcile an in-progress
   edit before releasing its target. Cancel stale picks. Prune invalid
   inspector stops and restore focus to the nearest surviving control.
   Ephemeral IDs must never become durable history stops.

### Keep and Freeze

| Command | Owner writes | After the cause ends |
| --- | --- | --- |
| Keep | A stable layer and mapping with the live source rules and chosen bindings | Source changes continue to update the layer, even when temporarily empty |
| Freeze | A new static layer with the permitted occurrence references and positions from one accepted sample and frame | Later rule or position changes leave the captured layout intact |

Keep targets the selected branch. Preview its scope, member change,
links to other layers and save destination. Resolve live inputs to
stable references. Replace the automatic conflict gate with the chosen
mapping's own selection rules. A source with a wider membership than
the overlap must disclose the additional rows before saving. A binding
to a temporary sibling needs a durable source, an explicitly accepted
dependency or removal. Never keep the sibling by surprise. Retain the
draft and identify unresolved inputs on failure.

Freeze is independent of Keep. Carry exact repeated appearances with
their source references, frame and fixed positions. It captures layout,
not document bytes, an active script, new access rights or the source's
future contents. Content retention needs its own permitted operation.
Do not restore a missing source from cached text. A stored layer is
still subject to live access checks.

Use the existing layer-set revision check and owner transaction. A
personal Keep takes effect on acknowledgment. A named or shared binding
stays in the reviewed arrangement draft until Apply. Discard publishes
nothing. If the conflict ends during a save, reconcile the request by
its revision and idempotency key. A missing transient handle must never
resolve to a newly arrived layer with the same name. On success retarget
the pane by identity. Undo withdraws only the kept binding and reevaluates
the current demand. The same conflict can still justify a temporary
layer. Neither outcome removes an underlying page.

## From browsing to bodies

Arrange shows a list of layers with source, count, rule, visibility and
motion state. Add an empty layer, use a selection or follow a reading.
A destination selector beside the address field determines where **new**
surfaces go. Moving an existing surface changes membership. Following a
link in place preserves that surface’s explicit membership; a resource
rule follows the addressed resource instead. The picker must say which
one the user is changing. A rule can make newly visited pages appear in
another layer without rewriting the surface’s trail.

Evaluate each reading once for its admitted source revision and scope.
A membership explanation can say “matched saved query”, “included by hand”
or “excluded here”. Under D66 the result is
`(matches ∪ includes) − excludes`. Match by typed identity, not URL text.
An explicit include already matched by the reading does not add a duplicate.
Distinct solution occurrences survive. A member exclusion covers its
occurrences in that layer; an occurrence exclusion affects only that row.
Keep a missing member unresolved. Refuse cyclic derivations, including a
rule that selects its own generated positions. Sorting is not movement
unless rank explicitly drives an arrangement.

Proposed runtime key:

```text
Simulation = (graph incarnation, arrangement identity, set revision, admission generation)
Body = (layer ID, reading or manual membership ID, stable occurrence key)
Frame = (simulation, source revisions, input generation, tick)
```

A body points back to its source, surface when applicable, and disclosed
relationships. Reuse the body through a sort; replace it on identity
change. If the provider cannot identify a repeated row across refreshes,
expire the old handles instead of transferring a pin by row number. Map
body keys to dense frame-local indices. Solve and present each accepted
frame with matching hit targets, accessibility tree and records. Existing
`DynamicsTarget::Access` and `Pair` in Cartography `dynamics_inspection.rs`
only carry member UUIDs. An occurrence target must also identify the layer
and frame. A delayed drag or click cannot act on a recycled index.

## Interactions and cost

Use a sparse set of explicit pair rules. Unlisted layer pairs are isolated
under D67. Compute internal forces from the layer’s own
dynamics. A cross-layer coupling opts in to a specific effect:

| Effect | Inputs and consequence |
| --- | --- |
| Contact | A symmetric pair passes broad-phase candidates to collision testing. Suppress disabled pairs before contact solving. Pinned bodies can obstruct; they cannot be displaced. |
| Link | A disclosed relationship supplies endpoints and an optional strength. Resolve the actual occurrences; avoid an accidental Cartesian product for repeated rows. A visible link can remain physically inert. |
| Field | One layer can export a boundary, density or vector field. A named receiving layer samples it. A one-way influence does not apply a reaction to the sender. |

A compact Forme could expose its occupied rectangle as a boundary. Exempt
its own cells from exclusion and let selected layers repel nonmembers.
Cartography `forme_region.rs` currently validates one region with unique
member IDs. It needs per-occurrence binding before the same member can
be held differently in two layers. The collapsed stack would publish its
own smaller bounds. Moving a boundary cannot add or remove Forme members. It can change
the result of a separate field sampling that slot. Attribute that change
to the layout. Keep draft results separate from committed membership.
See the [citation desk](2026-12-01_graphshell_synthesis_plan.md#p5b-compose-fields-on-map)
for keyed overlap, a remote receiving field and a moving probe.

Compile the enabled pairs into adjacency lists. Partition disconnected
components into independent solves. Connected layers share one coordinate
space, unit convention and tick. Start each tick from one snapshot, gather
per-layer forces and enabled pair effects, resolve contacts and integrate
each body once. Feedback reads the previous completed state. Two-way link
forces are accumulated once per pair; directed fields are not collisions.
Enforce isolation in force kernels, neighbor queries and aggregate trees as
well as contact masks. Disabling contacts alone leaves long-range forces
leaking across layers. Reuse native masks only for exactly representable
policies; otherwise filter candidate pairs by full layer identity or refuse
the unsupported backend. Never wrap a layer number into a mask bit.

Measure bodies, active couplings, broad-phase candidates, links, field
samples, solver time, transfers and missed input frames. With `L` layers
and `E` enabled pairs the policy index costs `O(L+E)`. Actual force work
depends on the selected laws and candidate density; an all-to-all law can
still be quadratic. Bound admitted work across the entire scene, not once
per layer. Present a cost estimate before enabling a dense coupling.
Avoid allocating a worker, texture or GPU device per layer. A visibility
toggle is local; skipping a hidden source changes the physics if a visible
recipient depends on it. Sleep only complete inactive components. Record
the reason when motion pauses. Never silently discard selected effects.

Route CPU work through the existing [web transport](../ports/graphshell/src/web_physics_worker.rs)
or the corresponding native executor. Bound pending snapshots and reject
late frames by the full generation key. On worker failure continue from
the last accepted tick under D41’s bounded fallback, or report unavailable
motion. Reduced motion and keyboard operation must retain the ability to
inspect, select, move and pin members without animation.

## Sharing and local motion (D68)

Admit each source, reading, relationship and rule before simulation. A
viewer without access to a layer must not infer it via moving bodies,
counts, hidden collisions or an exported field. Partition the admitted
input before computing motion on each device.
On revocation withdraw dependent results and invalidate old worker output.
A private filter is not an access boundary.

Share authorized definitions, initial positions and anchors. Each device
runs its own simulation. Moving an unpinned page changes its local motion.
Editing a shared anchor changes an input to the simulation, subject to the
ordinary permission and revision checks. Motion itself is not a series of
Mere writes. After reconnect, resolve the shared edits and recompute the
affected bodies locally. Inspect the inputs rather than promising that two
devices render the same tick.

## Agreed choices

| Synthesis | Mark’s choice, 2026-12-20 | Consequence |
| --- | --- | --- |
| D65 | Independent body per occurrence | Two pins on one page can differ. Cost scales with appearances. |
| D66 | Saved query with inclusions and exclusions | Show why a page belongs, even after a query changes. |
| D67 | Pair-specific effects, including one-way fields | A boundary can repel pages without receiving a reaction. |
| D68 | Share permitted rules, seeds and anchors, solve locally | Peers can differ visually. An offline peer can still move its own pages. |

## What would justify removing the four loaders?

Separate their seeded demo setup from simulation capabilities. N-body
and particle life can inform pair-force laws. Life and sand need cell
state and an update rule, not merely a force preset. Keep a simulation
as a provider only where it can expose useful data or accept meaningful
inputs. A cell field derived from admitted activity could drive a chosen
layer; a painted bitmap cannot. Compare behavior, controllable parameters,
work per tick, reset and replay before retiring an existing effect.

## Acceptance checks

- Trigger conflicting maps for three pages in one frame. Check two
  temporary branches, six showings and no writes. Reverse map order,
  add an unrelated page and repeat the tick. Verify stable identities.
  Lose the overlap one page at a time. Keep one branch and check that
  the membership still updates after exit. Separately freeze the sample
  and verify its positions through reorder and reopen.
- Switch from an occurrence at 320 to its match projected at 470.
  Check the corrected screen point, unchanged zoom and unchanged world
  coordinates. Try an absent match and an ambiguous one. Follow a trace
  and cancel. Check focus, camera and the existing Forward choices.
- Repeat the Date and Source example above with local, predicate,
  matched-ID and projected-data bindings. Hide the sender and compare
  with a revoked sender. Restore with a stale payload. Show one layer,
  both and a separate pane. Verify unchanged physics until an explicit
  cross-layer effect is enabled. One page can satisfy two exact maps
  with separate bodies and one underlying resource.
- Load an unlayered scene and sets of 1, 3, 4, 17 and 33 layers. Exercise
  the last pair and the first pair independently. Reorder, rename, reopen
  and confirm stable IDs. Detect truncation by deliberately aliasing bits.
- Keep two occurrences of one resource in a sorted reading. Pin only one,
  change membership during a drag, reopen from another pane, then deliver
  the old pointer event and worker result. Both must be refused.
- Replay identical input with an isolated neighbor present and absent.
  Its presence must not perturb positions, forces or contacts in the other
  layer. Enable one documented effect and observe its expected influence.
  Reverse a one-way field and verify the unaffected side switches.
- Save, query, export and reopen an admitted set through native and web
  storage. Exercise a stale edit, missing source, historical cursor, draft
  conflict, revoked layer and unsupported schema. Verify the original bytes
  survive a failed restore and no hidden interaction remains.
- Preview a membership query, an exclusion and a coupling, then cancel each.
  The stored set, every body's position and all pins must be unchanged. Apply
  one and confirm that its members match the preview exactly. Change the set
  from another pane during a preview and confirm that applying is refused.
- Operate the list, pair editor and inspection with keyboard and accessible
  names. Measure fixed-tick replay, worst dense pairs, idle work and worker
  loss with the same scene on both hosts. Compare CPU and GPU trajectories
  within published tolerances rather than promising pixel identity.
