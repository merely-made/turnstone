# Servo layout patch

Source: [servo-layout 0.9.0](https://crates.io/crates/servo-layout/0.9.0),
Servo commit `d3c09dcb1e33f1106af961a2bb2e9db953b1edf8`, MPL-2.0.
Archive SHA-256: `14cae69b05fe40c703915e9ae7634e44979af661dcfe33df8ae0f82a0c1b04d1`.
Keep the published Cargo manifest and source, omitting the package lock,
workspace manifest template and packaging metadata.

For [Servo #47164](https://github.com/servo/servo/issues/47164), `layout_impl.rs`
unions a text node's own fragments in document CSS pixels.
`accessibility/mod.rs` shares that index within an update only.
`accessibility/accessibility_node.rs` publishes or clears the run's bounds.
Document whitespace is hidden only when line layout discarded it.
Scroll and host transforms remain with the existing tree owners.

`accessibility/html.rs` names the HTML web area from its own head title,
including title-only changes and removal. It resolves text field and button
names separately. Static text is navigable except where a control or heading
already speaks it. Hidden or empty runs must not offer text ranges.
Enabled buttons and links expose Click, the action Servo's script thread
handles. Layout rechecks the current node and its visibility after applying
DOM changes, before handing off to script. This is not a complete HTML
accessibility mapping.

Retire the corresponding changes as upstream supplies them. Check all four
`cue_ui_mixed.scn` captures with native lint and
`scripts/check-cue-mixed-a11y.py <receiving>` (add `--macos` when reviewing
Mac output elsewhere). Then verify with VoiceOver:
read the heading, field, button and paragraph once each. At the final
capture move the VoiceOver cursor to the retained heading, then use
VO-Shift-F4 and VO-F3 to check the focused page name. Move to the Servo
button and press VO-Space once. Use VO-F3 again before moving the cursor.
It should identify the result document, not the window or its heading.
With `grafting_servo::a11y=debug` and
`turnstone::servo::a11y=debug` in `RUST_LOG`, pass
`--dispatch-log <stdout.log>` to the same checker. It matches the
button's tree and node to both debug events. Check the result page's
click count too. A page change alone cannot distinguish AXPress from
pointer fallback.
