# Named arrangement opening activity

## 2026-12-29 · X-PC

On f1491f1 with D125 changes, the native Turnstone build and the
Graphshell web library check for wasm32-unknown-unknown passed. The
focused Turnstone library run passed 111 tests (15 named arrangement
tests), including reading, activity, placement, source binding, scope,
session and layout controls. An earlier test tried to pin A while
inspecting B. The binding correctly refused. The revised test explicitly
follows Map to A, checks that the pin was accepted and changes Map to B
before checking the saved pin on Open.

Two private X11 runs used lavapipe and disposable profiles. In the first,
Arrange beside Map created a named draft. Choosing Read, undoing, redoing,
applying and opening showed Read beside Arrange. Editing to Current
activity and recapturing while on Read then opening from Roster retained
Roster. The second used a local fixture with A in Read and a named Map
layout containing a B/C reading split. Open kept Read. Window titles and
locations changed from A to B, then to C on focusing the second tile.
Alt+Left on B did not return to A. The saved workbench had B and C in
separate stacks. These were local graph documents with live content off,
not a network or page-rendering check. Browser verification here is a
compile check and shared model coverage, not an interactive browser run.

Local logs and screenshots: X-PC, Code/testing/turnstone/2026-12-29-arrangements.
