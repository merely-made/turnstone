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

Retire the patch when upstream supplies text bounds and the four
`cue_ui_mixed.scn` captures pass native accessibility lint with that version.
