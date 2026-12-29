# Activity rail and placement

## 2026-12-29 · X-PC

Desktop: isolated Xvfb, xfwm4, private D-Bus, lavapipe, XTest and an
empty profile. The stock sample showed Map, an empty Read (selecting a
Map node did not create a visit), Roster, Overmap, Places, Inspect, Arrange,
Memory and Settings in the stage. Map retained node/4. Right-click Roster
opened it beside the base; switching to Inspect kept the Roster selection.
A Memory lens displayed history independently. An edge drop had a preview;
Escape retained two panes and completing the drag made three. At 520 pixels
the focused pane and switcher replaced the visual split, which returned at
1320 pixels. The first keyboard pass exposed a premature popup dismissal.

Web: built graphshell-web for wasm32-unknown-unknown. The full debug
name section exhausted available memory in the binding tool. Removed debug
names, used Binaryen and generated the web bindings on the same host.
In a private WebKitGTK window with WebGL2 and an empty local Mere, all six
admitted activities rendered. Overmap remained active with Roster beside
it; two Roster views were distinct. A drag to the right of Roster previewed,
cancelled and then placed Inspect. Open in new window connected the Overmap
presenter and displayed Local Mere. Return pane restored its station.

Desktop follow-up: F6 to the rail, Tab to Read and Shift+F10 opened the
placement menu. Escape returned to the rail. Shift+F10, Down and Enter
opened a separate Reading lens. A local HTTP fixture served 180 numbered
paragraphs. After Open in tile, scrolling to passage 10, then selecting
Inspect and Map, Read showed passage 10 again. The first process restart
showed the saved split but lacked the publisher while its Map was covered.

On a second restart, before any click, Inspect followed the selected
node/4. After integrating 1f96e06 the same profile restored that source
and presented three legible tabs at 520 pixels. Choosing Roster in the
switcher left Inspect marked on the rail; choosing Map from the rail then
restored Map, Roster and Memory when widened. Roster still highlighted
node/4. The Overmap menu, Read drop cue and Escape cancellation worked
on this build. The final web target check includes the shared compact
projection change; the WebKitGTK interactions above preceded that change.

Checks: a focused desktop run passed 191 tests. An earlier full library
run had five failures. Three child processes were unable to reopen the
test executable after a simultaneous rebuild, a custody fixture required
a private socket directory and the local Intel backend lacked a compute
shader extension. All five passed on the stable executable with a private
umask and software rendering. A new compact test expected only three
stations in the unswitched layout. Read-first already includes Map, so the
test now compares the exact four identities against the two projected
ones.

On the rail changes over 1f96e06, `cargo test -p turnstone --lib --
--test-threads=1` passed 2,088 with 16 ignored (private root, umask 077,
lavapipe and software GL). The final native build over 58bd673 also
restored the source and split. Open in new window made a Memory lens
with another Memory still in the primary split. Resizing that lens from
800×600 to 516×402 and closing it preserved the original three panes. The integrated rerun over 58bd673 passed all 85
selected tests covering activity state, named and constrained layouts,
keyboard and accessibility menus, frames, drive and overlapping input.

Captures and logs: X-PC Code/testing/turnstone/2026-12-29-rail (head2,
head3, head4, head5, head6, head7, web2). Screenshots are observations, separate from the automated checks.
