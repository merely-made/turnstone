# Inspect linked data in kept sources

**Status (2026-12-02)** In progress. The three consumer features share a native browser acceptance run. D1–D8 govern their inputs, ownership and retention.

## Phases and done-conditions

### RDFS in kept-source validation

A selected lens can request RDFS. Show which inferred statement affected a finding and let the reader open the source statements that support it. Preserve the capture identity, rule selection and interpretation used by a saved revision. Older saved validations reproduce their original asserted-only result.

Done when an inferred property makes a SHACL shape apply, removing a required premise removes that inference, and a statement in an unrelated capture cannot satisfy the shape. Reopening the historical result offline identifies the same rule and source blocks.

### Inspect identity

Expose Mere's DID and reciprocal WebID checks from the selected source. Show the identifier, the evidence used and what the check established. Turnstone owns document acquisition and the connection to the user's selected capture. Mere checks the supplied controller document and the selected RDF graph.

Done when the native action resolves a supported `did:key`, checks a `did:web` document, and distinguishes reciprocal from one-way identity links. A different document subject and a matching statement in the wrong graph must both fail. Show which retained inputs can be checked again offline.

### Check a signature

Run Mere's single `eddsa-rdfc-2022` assertion verifier on a specific JSON-LD block. Bind the result to its capture, block ordinal, expected controller and context inputs. Show the signing controller and method separately from any issuer claim.

Done when the ordinary browser action verifies both W3C Appendix B examples. Altering a signed claim, choosing the wrong controller or omitting a required context must prevent a successful result. Changing the selection while a check is running must never attach that result to a different block.

### Native integration and offline reopen

Assemble one Turnstone build that uses the supplier APIs above. Record its resolved dependency set through the existing hooks. Exercise the actions with public inputs, close the application, stop the origin, and reopen the same kept evidence from a fresh process. Confirm the selected inputs, results and original blocks. Capture the visible result and keep run outputs under the workspace testing directory within the 100 MB budget for this task.

## Findings

- 2026-12-02. The current [kept-source worker](../src/trail_memory/kept_validation.rs) calls Graphshell's pinned SHACL projection for a named source graph. The [shape pack reader](../src/trail_memory/kept_validation/shapes.rs) retains pack bytes and selection but passes only checked shapes into that path. Mere's existing RDFS evaluator operates on the default graph. The graph admitted to inference therefore needs an explicit scope.
- 2026-12-02. Turnstone's published dependency resolution at `a7f5d1ab` includes Mere `b94c73ef`. The same resolution uses Oxigraph `ba9a2ae3`. Appendix B.2 passed upstream on `83775129` after the parser retained successive type-scoped contexts. A dry run of the Turnstone resolver moved just the ten packages from that fork to `83775129`. The browser's `mere` dependency does not currently request `data-integrity`.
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

- 2026-12-02. Mapped the production callers and existing Windows offline-reopen scenario. The feature lanes are at the product-decision checkpoint.
- 2026-12-02. Assembled the native inputs under `Code/testing/turnstone/mere-feature-adoption`. They include the two signed examples, an unsigned neighbor, separate schema and claim blocks, and mismatched source, signer and identity controls. The combined browser run awaits the three product actions.
- 2026-12-02. Implementation of the three consumer features began. The prepared native gate is queued for their integrated build.
