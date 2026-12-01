# Retained answers

Moved from `README.md` on 2026-11-30. The text is unchanged apart from link paths.

`Ask retained text` opens an answer pane for the current browsing session.
It connects to Djinn's `inference.ask` route using `GRAPHSHELL_APP_ENDPOINT`
(or the configured default endpoint). Djinn must have an inference model
selected in its owner settings. The pane shows streamed text, token progress,
pause/resume/cancel, and past asks. Source buttons open the exact retained
version with its hash and character range. An exact-quotation annotation means
the supplied passage appears verbatim; a source marker records the model's
reference to supplied material.

The trail actor lends retained text to the resident while the pane is open.
Only passages supplied to an ask enter its sealed run journal. This first
handoff refuses publication JSON above 128 KiB; use a smaller browsing session
when that limit is reached. The native I5 receipt (`Code/testing/turnstone/receipts/resident_inference_i5_windows_20261016/native/execution.json`)
qualifies the pinned GPU model, pause/resume, cancellation, and restart with
the fixture origin offline. It uses a test-owned native Djinn resident.
