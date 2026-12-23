# How two pages connect, and seeing a change before applying it

**Status (2026-12-23):** P1 to P4 are built (D1 to D3). No decision is open.
The type sketches below were written before the code; where they differ, the
code is right.

The Map shows that two pages belong to the same research. It does not say how
one leads to the other. This plan adds that answer, in sentences, with the
route lit on the Map. It also sets one rule for changes that alter what
several views show: display the result first, apply it second.

This plan takes over "Show connections" from phase P3 of
[the Compare plan](2026-10-21_compare_selection_and_shared_scenes_plan.md).
Compare, sequence reading, scoped search and saved scenes stay there.

## Decisions

Mark answered a ranked list drawn from the Critique design studies on
2026-12-22.

- **D1. Explain a connection in sentences and light the route on the Map (Mark, 2026-12-22).**

  Mark, on naming the pages between two ends, with the relationship at each step and its direction, highlighting the route on the existing Map instead of drawing a separate diagram: “yeah, agreed”.

  Outcome: new. The text is the answer and works without the Map. The Map highlights the same pages and links. There is no second drawing of the route.

  Links: area panes · plans connections-and-preview P1, connections-and-preview P2, connections-and-preview P3 · summary Say how two pages connect in sentences and highlight that route on the Map

- **D2. Show the result of a shared change before applying it (Mark, 2026-12-22).**

  Mark, on “Use selected revisions” saving first and showing the new results afterwards, and on simulation layers needing the same preview: “indeed, could be added to that plan”.

  Outcome: new. A change that alters what other views show states its result and its reach first. Nothing is written until the person applies it. Cancelling leaves the stored bytes as they were.

  Links: area panes · draws on graphshell-synthesis D66, graphshell-synthesis D67 · plans connections-and-preview P4 · summary Preview the result and reach of a shared change and write nothing until it is applied

- **D3. A visit counts as a connection, ranked last and labelled (Mark, 2026-12-22).**

  Mark, on whether going from page A to page B, with nothing else joining them, counts as a connection, given a draft that says yes, ranks visits last, labels them as visits and has a switch to hide them: “yes for that one too”.

  Outcome: new. Routes include visits by default. A route that needs a visit ranks after every route that does not, even a longer one. Its step is worded as a visit, so it never reads as one page citing or linking to the other. The answer view has a switch that leaves visits out.

  Links: area panes · plans connections-and-preview P1, connections-and-preview P3 · summary Count visits as connections, ranked last and labelled, with a switch to hide them

“That plan” could mean this one or the
[simulation layers design](2026-12-20_simulation_layers_design.md). The rule
and the linked-query case are written here, and the layers design now requires
the same preview for layer edits.

## What exists

| Code | What it gives, and where it stops |
| --- | --- |
| `graphshell/host/crates/incipit/graph/src/graph/query/traversal.rs`: `shortest_path` | One undirected route as node keys. No relationship, no direction, no alternatives. Only `is_reachable` and tests call it. It walks `neighbors_undirected`, which keeps edges with held topology. |
| `graphshell/host/crates/incipit/src/navigation.rs`: `relationships` | Direction-aware rows for one page (“Cites”, “Cited by”) over `projected_relations`. The label function is private and serves one hop. |
| [Relationship navigation](../src/relationship_navigation.rs), [focus cards](../src/focus_card.rs) | A `RelationshipTarget` names graph, source, member, kind and direction, and is rechecked before use. `Command::Peek` opens a page on the Map without moving the reader. |
| [Related menu](../src/chrome_view/navigation_menu.rs) | `relationship_picker` already picks a second page by name for “Add relation”. |
| `graphshell/host/crates/canvas/cartography/src/canvas/grammar_view.rs` | Emphasis comes from selection, foreground pins and hover, collected in `GrammarFrame::loud`. `link_tone` dims every other link. No host can light a chosen set of pages and links. |
| [Current page marker](../src/current_page.rs), the pin mark in `canvas/frame/pin_mark.rs` | Two marks a route must not be confused with, beside the selection ring. |
| [Linked queries](../src/trail_memory/linked_query.rs): `execute` | `Operation::Bind` updates the bindings in memory, evaluates the rows, then writes the catalog. The evaluated rows exist before the write, but the person sees them only after it. |

The two readings of “linked” differ. `shortest_path` follows held topology;
Related and Inspect follow `projected_relations`. A route has to use the
second, or it can name a step that Inspect does not list.

## Routes

A new module in incipit, `navigation/routes.rs`, shared by every host:

```text
RouteQuery  { graph: G, from: Uuid, to: Uuid, limits: RouteLimits, visits: bool }
RouteLimits { routes: 3, hops: 6, visited: 20_000 }
Route       { steps: [RouteStep] }
RouteStep   { from: Uuid, to: Uuid, relations: [StepRelation] }
StepRelation{ kind: RelationTerm, against: bool, label: String }
Routes      { revision, routes: [Route], end: RouteEnd }
RouteEnd    = Complete | NotConnected | SearchLimit | MissingPage(Uuid) | SamePage
```

- **Neighbours.** Build adjacency once per query from `projected_relations`,
  the source `relationships` reads. Walk links either way. `against` is true
  when the step runs from a link's target to its source.
- **Order.** Routes that need no visit come first, then routes that do (D3).
  Within each group, shortest first, then stated relationships over plain
  hyperlinks. Break remaining ties by page title, then member UUID, so an
  unchanged graph gives the same answer.
- **Visits.** `visits` defaults to true (D3). When false, visits are left out
  of the adjacency, so a pair joined only by visits is `NotConnected`.
- **Alternatives.** Simple paths only: no page twice. Yen's algorithm over the
  adjacency gives the next shortest, first without visits and then with them.
  Two pages joined by several links make one step with several `relations`,
  never several routes.
- **Limits.** All three are settings with the defaults shown. Reaching
  `visited` returns the routes found so far with `SearchLimit`. That is
  reported as an unfinished search, never as “not connected”.
- **Access.** The query reads the graph the pane was admitted to and nothing
  else. A page or link outside it cannot appear, be counted, or be hinted at.
  “No connection found among the pages here” is the wording for
  `NotConnected`.
- **Freshness.** `Routes` carries the graph revision it was computed at. A
  host recomputes when the revision moves and drops an answer for an older
  one. Opening a step rechecks its `RelationshipTarget` first.
- **Labels.** Make `relationship_label` public within incipit and use it for
  each step, so a step, a Related row and an Inspect row use one phrase.

### In words

Each route is one sentence, built by a single function in incipit:

> **Field notes** cites **Drift survey**, which is linked from **Tide tables**.

- Name every page and every step's relationship, in the direction being read.
- A step with more than one relationship names the first by the order above
  and adds “and 2 more”, which opens the full list.
- Label each alternative by its first intermediate page: “By way of Drift
  survey”. A direct link is “Directly”. When two alternatives share their
  first intermediate, name the first page at which they differ.
- Put the number of links after the name, as secondary text.
- Page names are buttons. Activating one peeks at it (`Command::Peek`); the
  reader stays where it was.

## Asking the question

`Action::ShowConnection(Command)`, declared through Hest with effect class
`Curation`, since it changes what is shown and not the graph. The command
chooses a second page, asks about two pages, or carries a press on the card.

- In Related and in Inspect's **Linked pages**: “How is this connected to…”,
  which opens a page picker in the card. `from` is the page the menu is about.
- With exactly two pages selected on the Map: “Show how these connect”, offered
  in the palette and the Map's context menu, first selected as `from`.
- The answer opens beside the thing it was asked from. It shows both ends, a
  **Swap ends** button, a **Visits** switch (on by default), up to three routes
  with one expanded, and **Done**.
- Keyboard: routes are a radio group, arrow keys move between them, Enter
  peeks at the focused page, Escape is Done. Focus returns to where the
  question was asked.
- Narrow panes keep the route names and drop the link counts first.

## On the Map

Canvas gains one emphasis input that hosts set and clear:

```text
Canvas::set_route(Option<RouteEmphasis>)
RouteEmphasis { members: [Uuid] }   // in reading order; links join neighbours
```

- Members on the route carry their own mark and are labelled. The route is
  drawn as a layer of its own over the links, wider and at full tone.
- Emphasis is not selection. `selected_members`, foreground pins, retained
  attention, positions and the saved scene stay unchanged, and clearing it
  restores the previous frame.
- The route needs a cue that survives greyscale. Use link width plus an
  arrowhead in the reading direction. The selection ring, pin mark and current
  page marker keep their shapes and can sit on a route page.
- A route page hidden in a fold lights the fold. A route page outside the
  Map's scope is listed in the sentence with “not shown on this Map” and the
  scope is not widened.
- Both the document-drawn nodes and the GPU node tier draw the emphasis.
- A Fit route button moves the camera. Showing a route does not.

## Seeing the result first

The rule for D2, wherever a change alters what other views show:

1. **Result.** Compute what the change would produce from the same function
   that will apply it.
2. **Reach.** Name what else would change: “2 matches become 1. *Drift · Field
   notes* would leave this view.”
3. **Apply or cancel.** The apply button says what it does (“Use this
   edition”). Reading the proposed item is a separate action from using it.
4. **Nothing written.** Cancelling, closing the pane or losing the process
   leaves the stored record byte for byte.
5. **Still true.** The proposal carries the revision it was computed from.
   Applying against a newer one is refused and the proposal recomputed.

For “Use selected revisions”: split `Operation::Bind` into `ProposeBind`,
which evaluates and returns, and `ApplyBind`, which repeats the checks,
compares the catalog revision and writes. `Outcome` gains the difference
between the present and proposed rows, matched by row identity: kept, added,
removed. A saved view that shares a changed source is in the reach list,
because `Catalog::bindings` is shared by all of its views.

## Phases

**P1. Routes and sentences (Graphshell).** The route module, labels and
sentence builder. *Done when* tests cover: a direct link; a chain read with
and against its links; two pages joined by several relations; three
alternatives in a stable order; a cycle; a missing page; the same page twice;
no connection; a search stopped by each limit; a route through a visit ranked
after a longer route without one, worded as a visit, and absent when `visits`
is false. A withdrawn or unadmitted link never appears in a route or a count.
Every step a route names is also a `relationships` row for both of its pages.

**P2. Route emphasis (Graphshell).** `set_route` on both node paths. *Done
when* setting and clearing it leaves selection, pins, positions and the saved
scene equal to their prior values, a page can carry selection, pin, current
page and route cues at once, folds and out-of-scope pages behave as above, and
the route is legible in a greyscale capture on light and dark backgrounds.

**P3. Asking and reading the answer (Turnstone, native and Companion).** The
command, its three entry points and the answer view. *Done when* one native
scenario asks from Inspect, switches to the second route, peeks at an
intermediate page and closes, with the reader's page and scroll position
unchanged; the same path passes by keyboard alone; the Companion answers the
same question with the same sentences from the shared function; and a graph
edit made while the answer is open updates or withdraws it. Turning **Visits**
off removes routes that need one and says so when none are left.

**P4. Preview before apply (Turnstone).** Propose and apply for linked-query
revisions. *Done when* tests show the catalog bytes unchanged after a proposal
and after cancel; the previewed rows equal the rows after applying; a proposal
against an older catalog is refused; and a second saved view affected by the
change is named before it is applied.

P1 comes before P2's capture and P3. P4 is independent.

## Findings

- 2026-12-22: `shortest_path` and Related read different edge sets (held
  topology against `projected_relations`), so P1 cannot wrap `shortest_path`.
- 2026-12-22: `Operation::Bind` already evaluates before it writes. P4 is a
  split of one operation, not a new evaluator.

- 2026-12-23: `GrammarFrame::loud` also changes which labels and links other
  pages show, so the route has its own mark (`marks::ROUTE`) and its own layer.
  Clearing it then restores the frame without recomputing anything else.
- 2026-12-23: the card, the page picker and their wording live in
  `graphshell-host` (`connection_answer`), shared by the desktop and Companion.
  Each host carries out Peek, Fit route and Done, and handles Escape: it closes
  a peek first, then the answer.
- 2026-12-23: arrangement relations, such as containment, rank after stated
  relationships and hyperlinks and before visits.
- 2026-12-23: right-clicking one of several selected pages used to drop the
  others, so the Map's menu could never act on a pair. It keeps them now.
- 2026-12-23: Create writes at once only when it changes no saved query.
  Otherwise it asks first, by the same rule as new revisions.

- 2026-12-23: a route's line runs under page labels, so each label it crosses
  gets a backing in the Map's own background colour.
- 2026-12-23: Genet paints neither `outline` nor `text-decoration`. The desktop
  draws its own ring round the focused control of the answer
  (`src/ui/focus_ring.rs`), the Companion shows a border on focus, and page
  names are underlined with a border.
- 2026-12-23: the Companion's renderer refuses a rounded shadow, and refuses the
  whole frame with it. Cambium puts one inside a selected radio button, so any
  selected radio button would freeze the page. The Companion's sheet turns that
  shadow off. The cause is still there, in Cambium's sheet and Netrender's
  `paint_list_render`.

## Progress

- 2026-12-22: plan written. Inspect's named linked pages and the Map's pin mark
  landed separately, and are the surfaces P2 and P3 build on.
- 2026-12-22: D3 settles whether visits count. No open question remains.
- 2026-12-23: P1 and P2 landed in Graphshell as `15a5ff07`, with label backings
  and underlined page names in a follow-up.
- 2026-12-23: P3 and P4 built in Turnstone. `scenarios/connection_answer.scn`,
  `connection_routes.scn` and `connection_routes_light.scn` drive the desktop,
  and `ports/graphshell/web/scenarios/connection_answer.scn` the Companion.
