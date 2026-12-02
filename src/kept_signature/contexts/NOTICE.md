# Offline proof contexts

These are the three published context documents used by the W3C EdDSA Data Integrity Appendix B.1 and B.2 vectors. The verifier retains the exact bytes used with each retained source and script.

- `credentials-v2.jsonld` is the [W3C Verifiable Credentials v2 context](https://www.w3.org/ns/credentials/v2).
- `examples-v2.jsonld` is the [W3C Verifiable Credentials examples context](https://www.w3.org/ns/credentials/examples/v2).
- `citizenship-v4rc1.jsonld` is the [W3C Credentials Community Group citizenship context](https://w3c-ccg.github.io/citizenship-vocab/contexts/citizenship-v4rc1.jsonld), served for `https://w3id.org/citizenship/v4rc1`.

The Verifiable Credentials contexts are distributed under the [W3C Software and Document License (2023)](LICENSE-W3C-2023). Copyright © 2025 World Wide Web Consortium. All Rights Reserved. This work is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY, without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. [VC Data Model repository license](https://github.com/w3c/vc-data-model/blob/main/LICENSE.md)

The citizenship context comes from the W3C Credentials Community Group Citizenship Vocabulary. The group licenses its reports under the [W3C Software and Document License (2015)](../../../crates/turnstone-ontology/assets/LICENSE-W3C). [Citizenship Vocabulary repository license](https://github.com/w3c-ccg/citizenship-vocab/blob/main/LICENSE.md)

**Check with local contexts** accepts a JSON object whose keys are context
URLs and whose values are the original JSON context documents as strings.
Local sets can add URLs alongside the bundled set. Successful checks seal
their controller document and context set under the active profile. Checking
the same kept script reuses those inputs after the original files are gone.
