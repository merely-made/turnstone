# Inspect linked data in kept sources

**Status (2026-12-02)** Assessment. The four lanes share a native browser acceptance run. Product choices about schema scope, identity retrieval and signer selection are open.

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

## Open decisions

- Can a lens use a separately selected, pinned schema source alongside the capture?
- Does a person request identity documents over HTTPS, inspect already-kept inputs, or configure retrieval on keep? For network retrieval, which credentials and redirects may the request use?
- How does a person choose the expected signer, and when does the choice persist?
- Does the capture-scoped inference adapter live in Turnstone, in Graphshell, or across Mere's inference engine and Graphshell's pinned host?

## Progress

- 2026-12-02. Mapped the production callers and existing Windows offline-reopen scenario. The feature lanes are at the product-decision checkpoint.
- 2026-12-02. Assembled the native inputs under `Code/testing/turnstone/mere-feature-adoption`. They include the two signed examples, an unsigned neighbor, separate schema and claim blocks, and mismatched source, signer and identity controls. The combined browser run awaits the three product actions.
