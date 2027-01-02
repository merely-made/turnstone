# Inspect linked data in kept sources

**Status (2027-01-01)** Local native report storage and reopening are
implemented. Joint qualification and publication are open. Follow
S12, D64 to D73, D81 and D82 in
`mere/design_docs/mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md`.

**Status (2026-12-29)** D1–D8 and the kept-data extensions are implemented.
Native offline reopening and saved queries in Firefox are verified.

## Phases and done-conditions

### View a completed check without running it again

A completed SHACL or ShEx check is a separate run on one pinned revision.
Save the original findings, inference support, source references, settings,
engine identity and clock. Read that run offline after restart without a
validator. An explicit recheck creates another run. Opening older history
must distinguish "Saved inputs only" from a saved report.

Done when opening a report cannot change its findings or identity, custody
and journal checks still protect its evidence, and tests cover a changed
engine and clock, lost sources, repeated checks and competing proofs.
Check storage reuse after sparse edits, bounded reads, interrupted writes
and retry of an unsaved result without another validation. Preserve
duplicate findings in order, including repeated members, their
nested explanations and each language of a message. Reopen the
first page format as well. Verify both languages in the native UI.

### Kept data, 2026-12-29

Applying [Mere standards-scale](https://github.com/merely-made/mere/blob/main/design_docs/mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md) D3, D4, D8, D9 and D10. Done when saved queries
read RDFa and microdata as well as JSON-LD, extension capture retains the
corresponding markup within its disclosure rules, and identity inspection
still reads only JSON-LD. A host sends each request after a grant. Show and
revoke grants per SPARQL endpoint and separately name any shared variables.
Keep a ShEx schema and shape map with a validation, or record the chosen
SHACL recursion mode. Reopen the same inputs and findings offline.
Re-admit the exact RDFS pack pinned by older saved selections.

### RDFS in kept-source validation

A selected lens can request RDFS. Show which inferred statement affected a finding and let the reader open the source statements that support it. Preserve the capture identity, rule selection and interpretation used by a saved revision. Older saved validations reproduce their original asserted-only result.

Done when an inferred property makes a SHACL shape apply, removing a required premise removes that inference, and a statement in an unrelated capture cannot satisfy the shape. Reopening the historical result offline identifies the same rule and source blocks.

### Inspect identity

Expose Mere's DID and reciprocal WebID checks from the selected source. Show the identifier, the evidence used and what the check established. Turnstone owns document acquisition and the connection to the user's selected capture. Mere checks the supplied controller document and the selected RDF graph.

Done when the native action resolves a supported `did:key`, checks a `did:web` document, and distinguishes reciprocal from one-way identity links. A different document subject and a matching statement in the wrong graph must both fail. Show which retained inputs can be checked again offline.

### Check a signature

Run Mere's check of Data Integrity proofs on a specific JSON-LD block: `eddsa-rdfc-2022`, `eddsa-jcs-2022`, `ecdsa-rdfc-2019` and `ecdsa-jcs-2019`. Bind the result to its capture, block ordinal, expected controller and context inputs. Show the signing controller and method separately from any issuer claim.

Done when the ordinary browser action verifies both W3C Appendix B examples. Altering a signed claim, choosing the wrong controller or omitting a required context must prevent a successful result. Changing the selection while a check is running must never attach that result to a different block.

### Native integration and offline reopen

Assemble one Turnstone build that uses the supplier APIs above. Record its resolved dependency set through the existing hooks. Exercise the actions with public inputs, close the application, stop the origin, and reopen the same kept evidence from a fresh process. Confirm the selected inputs, results and original blocks. Capture the visible result and keep run outputs under the workspace testing directory within the 100 MB budget for this task.

## Findings

- 2027-01-01. A single top-level result can contain the same bad
  member several times. Save the [details](../src/trail_memory/kept_validation/facts/shacl.rs)
  in order with their parent positions and language tags, not as a
  set keyed by value. Anonymous source shapes in those details need
  the same per-run labels as the outer result. Read a flat sequence
  so opening a page never has to recurse through stored SHACL data.
  The earlier SHACL and ShEx records keep their variant and field order.

- 2026-12-31. The [history entry](../src/trail_memory/kept_validation/history.rs)
  used to identify only the journal and inputs. Compiling them again
  coalesced distinct runs and could change the original answer.
  [Opening a selection](../src/trail_memory/kept_validation/original.rs)
  now reads the original with its clock, settings, rules and engine.
  Anonymous shapes get fresh labels even on identical input. Keep those
  labels per run so they do not change the [finding pages](../src/trail_memory/kept_validation/pages.rs).
  A rule can prove the same statement from two sources. Save the proof
  actually given, not the alternatives that a later engine might find.

- 2026-12-29. [Saved query permissions](../ports/graphshell/src/web_tree/query_view/service.rs)
  belong to an open editor, a source session and a revision. Saving or
  sharing a definition conveys neither permission nor an answer. Changing
  permissions cancels the outstanding request and discards the prior result.
  Freezing a granted result uses the displayed members without another POST.
- 2026-12-29. [Stored shapes](../src/trail_memory/kept_validation/shapes.rs)
  reopen the exact pack selection, including an implicit older RDFS version.
  A SHACL record without a recursion choice means the least fixed point.
  A ShEx record keeps the schema, format, compact shape map and both bases.
  Its shape failures cite the capture rather than borrowing SHACL inference.
- 2026-12-29. [Kept-page queries](../src/trail_memory/linked_query.rs) read the
  three markup syntaxes with the annotation vocabulary. In an HTML WebID
  profile, [identity inspection](../src/identity_inspection.rs) still limits
  evidence to JSON-LD scripts. An authenticated saver is not necessarily the
  author of statements on the saved page.

- 2026-12-02. At the initial review, the [kept-source worker](../src/trail_memory/kept_validation.rs) called Graphshell's pinned SHACL projection for a named source graph. The [shape pack reader](../src/trail_memory/kept_validation/shapes.rs) retained the pack and selection and passed checked shapes into that path. Mere's RDFS evaluator then operated on the default graph. This established the need for explicit inference scope.
- 2026-12-02. Turnstone's published dependency resolution at `a7f5d1ab` includes Mere `b94c73ef`. The same resolution uses Oxigraph `ba9a2ae3`. Appendix B.2 passed upstream on `83775129` after the parser retained successive type-scoped contexts. A dry run of the Turnstone resolver moved just the ten packages from that fork to `83775129`. The browser baseline did not request `data-integrity`.
- 2026-12-02. The [Source block reader](../src/shell/structured_source.rs) already identifies the capture and document ordinal and exposes the script's DOM text. Both W3C examples name an issuer different from the key controller. The verifier takes the expected controller and offline context cache as separate inputs.
- 2026-12-02. The [fetch port](../src/shell/fetch_port.rs) already distinguishes network and offline operation. DID document checks belong to Mere. Turnstone must correlate retrieved inputs to the requesting inspection without treating the identity document as a visited page.

## Decisions

### kept_source_interpretation D1: the lens and the person select the inference inputs (2026-12-02)

The lens requests RDFS. Its input is the kept capture plus any schema source the person explicitly selects and pins. Mark accepted this recommendation with the four-lane split. Outcome: refines the kept-source validation boundary.

Links: area linked data · draws on mere:engine-split D184 · plans RDFS in kept-source validation · summary RDFS reads the selected capture and pinned schema sources

### kept_source_interpretation D2: inspecting identity is an explicit fetch (2026-12-02)

Fetch the public identity documents when the reader asks to check. Offer to keep the inputs for offline rechecking. Mark accepted this recommendation with the four-lane split. Outcome: applies Mere's host-owned acquisition boundary.

Links: area linked data · draws on mere:engine-split D23 · plans Inspect identity · summary the reader requests identity documents and chooses whether to keep them

### kept_source_interpretation D3: the reader chooses the expected controller (2026-12-02)

Use a controller chosen for the check, with a separate option to remember the choice. Mark accepted this recommendation with the four-lane split. The successful result identifies the signer and verification method. An issuer named inside the signed document remains a claim in that document. Outcome: new.

Links: area linked data · plans Check a signature · summary signature checks use the reader's selected controller

### kept_source_interpretation D4: Mere scopes inference and Graphshell binds the pin (2026-12-02)

Mark accepted this ownership split. Mere owns scoped materialization, Graphshell owns the pinned host view, and Turnstone owns selection, controls and evidence. Outcome: applies the engine/workspace contract.

Links: area linked data · draws on kept_source_interpretation D1 · plans RDFS in kept-source validation · summary graph scope belongs to Mere and pinned validation belongs to Graphshell

### kept_source_interpretation D5: identity retrieval is anonymous and same-origin (2026-12-02)

Mark selected “Anonymous HTTPS, with redirects limited to the same origin”. Apply the restriction at each hop. The identity request carries no browser session credentials. Outcome: refines D2.

Links: area linked data · amends kept_source_interpretation D2 · plans Inspect identity · summary identity documents use anonymous HTTPS and same-origin redirects

### kept_source_interpretation D6: remember a signer for the source origin in this profile (2026-12-02)

Mark selected “For future checks from the same source origin in this profile”. The explicit remember choice is scoped by both origin and profile. Outcome: refines D3.

Links: area linked data · amends kept_source_interpretation D3 · plans Check a signature · summary a remembered signer is scoped to one source origin in one profile

### kept_source_interpretation D7: retain the vocabulary inputs used by a signature check (2026-12-02)

Mark selected “Bundle the three published contexts and allow explicit local context sets for others, retaining the bytes used”. The bundled contexts are credentials v2, credentials examples v2 and citizenship v4rc1. A saved check can reproduce the interpretation with its retained inputs after restart. Outcome: refines D3.

Links: area linked data · amends kept_source_interpretation D3 · plans Check a signature · summary keep the exact context bytes from bundled or selected local context sets

### kept_source_interpretation D8: select kept pages and local RDF files as schema (2026-12-02)

Mark selected “Kept pages and local RDF files, with the exact revision or file bytes pinned”. Evidence identifies the source block for a kept page or the retained data from the selected file. Outcome: refines D1.

Links: area linked data · amends kept_source_interpretation D1 · plans RDFS in kept-source validation · summary pin schema captures by revision and schema files by their bytes

## Progress

- 2027-01-02. T-PC, published Mere 2ebbced3, Rudof 81cd57ef and
  Oxigraph 7c342cdc. All 17 enabled kept-validation tests passed.
  The separately run native readback showed the three repeated
  findings in English and French, the saved SHACL and ShEx runs,
  and retry beside the previous revision when history was full.
  The default library passed 2,163 with 17 ignored. The old count
  check expected six fewer tests. All earlier names remained.
  See the Mere S12 receipts, “Turnstone on published suppliers”.

- 2027-01-01: The repeated-member example reopened after closing
  the store and removing the shapes file. It kept all three details
  and both languages on the parent and each child. The earlier
  postcard records passed byte-for-byte round trips. Joint checks
  continue under Mere S12.

- 2026-12-31: Native tests passed for original SHACL and ShEx results,
  reopening after restart, old inputs, changed engine, competing proofs,
  custody, stale revisions, interrupted storage, bounded reads, sparse
  edits and retry. The native renderer captured both languages and the
  unsaved state on T-PC. These are device readbacks of the pane with a
  test window. See the Mere S12 receipts, “Original validation reports”.
  The default native library and ontology tests passed after correcting
  how the settings editor names the two limits. Reopening preferences
  preserves edited values and supplies defaults for older files.
  Full consumer qualification and the supplier switch remain open.

- 2026-12-02. Mapped the production callers and existing Windows offline-reopen scenario. The feature lanes are at the product-decision checkpoint.
- 2026-12-02. Assembled the native inputs under `Code/testing/turnstone/mere-feature-adoption`. They include the two signed examples, an unsigned neighbor, separate schema and claim blocks, and mismatched source, signer and identity controls. The combined browser run awaits the three product actions.
- 2026-12-02. Implementation of the three consumer features began. The prepared native gate is queued for their integrated build.

- 2026-12-02. The combined Windows build at `0d0caa60f9503985dd15b2e7739eceeaa47c1f74` used Graphshell `133af42b`, Mere `f8368923`, Oxigraph `83775129` and Genet `a6d331f97`. The normal hooks passed and recorded the resolved package set. The executable SHA-256 is `fed32194f4e597af996a2ce1ade6253ef6057ba2fc389d2da0eb08a4188810f6`.
- 2026-12-02. The native run verified W3C Appendix B.1 and B.2 on the same kept capture, refused its unsigned neighbor, and used the remembered signer for B.2 after discarding the staged picker input. Separate controls refused a tampered claim, a different valid controller and an unavailable context. A locally selected context and both bundled-context checks were reproduced offline. The focused state test controls for a result arriving after a capture or block change.
- 2026-12-02. Inspect identity verified both reciprocal links and retained the controller and profile inputs. The fresh offline process reproduced the check using both retained inputs with zero acquisitions. The online run logged four anonymous same-origin hops through the injected wire transport. The `did:key` control resolved its key locally and acquired only the profile in two hops. The controls also refused a missing reciprocal link and a wrong controller subject. The headed run used fixture responses at the wire boundary. Separate transport tests cover cross-origin redirect refusal.
- 2026-12-02. The validation panel showed Alice's missing `reviewNote`, the inferred `reviewableSkill` statement, rule `rdfs7`, and the pinned schema file digest. A matching note in the independently kept page did not satisfy the selected capture's shape. The fresh process selected saved revision 2 and reopened the same source block read-only after the origin stopped and the picker inputs were removed. Separate native controls verified a changed schema premise, an asserted-only lens and a kept-page schema block. A focused regression covers the asserted-only legacy record format.
- 2026-12-02. Headed captures, public accessibility trees, transport traces, lock and verification results are under `Code/testing/turnstone/mere-feature-adoption`. The runner uses Turnstone's composed-frame controls and passes fixture paths at the picker boundary. It keeps the same synthetic custodian available across the two app processes.
- 2026-12-24. The signature check uses `mere::identity::proof::verify` (Mere's [standards plan](https://github.com/merely-made/mere/blob/main/design_docs/mere_docs/implementation_strategy/2026-12-22_standards_scale_plan.md), S9). It reads four cryptosuites instead of one, several signatures on one block, signatures made over earlier ones, and keys or signatures that have an end. The panel names the suite and says what "verified" leaves open: a credential that has expired or is not valid yet, a status that was not asked for, and signatures that were not checked. A signed block has no base address (Data Integrity 2.4.3), so one with relative addresses is refused, where it used to be read against the page. Knot files every receipt under the name `eddsa-rdfc-2022`, so a check of another suite leaves none until Knot's receipts can name theirs. W3C's published examples are in the repository, so the tests that need them always run.
- 2026-12-29. In the native panel, a recursive SHACL shape failed under the
  least fixed point and passed under the greatest. The ShEx check identified
  the offending value in the selected source. With the origin stopped and
  the picker inputs removed, a fresh process reopened the same finding and
  source from the saved revision. The run used a test custodian.
- 2026-12-29. In Firefox, a saved query could not contact the local test
  server before a grant or after revocation. The server received the local
  `?member` value only while its separate grant was on. Freezing kept the
  displayed member, sent nothing further and cleared the grants on the new
  revision.
