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

`accessibility/html.rs` resolves text field and button names when the
document changes. Static text is navigable except where a control or heading
already speaks it. Hidden or empty runs must not offer text ranges. The
host adapter currently rejects actions even though Servo's script thread
can handle Click. The new controls expose their semantics, not actions.
This is not a complete HTML accessibility mapping.

Retire the corresponding changes as upstream supplies them. Check all four
`cue_ui_mixed.scn` captures with native lint and
`scripts/check-cue-mixed-a11y.py <receiving>`, then verify with VoiceOver:
read the heading, field, button and paragraph once each. After the final
capture use VO-Space once and check the result page's click count. Tree
checks alone cannot verify speech or activation.
