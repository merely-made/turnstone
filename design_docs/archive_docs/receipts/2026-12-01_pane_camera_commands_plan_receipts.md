# Camera commands on the command pane: receipts

Plan: `design_docs/2026-12-01_pane_camera_commands_plan.md`.
Base revision `0e9e7494`, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`,
`x86_64-pc-windows-msvc`, dev profile, isolated target directory. Local lock:
genet.git `9529411283ec`, graphshell.git `4f737b8731dd`.

## 2026-12-01: P1

Before the change, with only the new test added:

```text
cargo test --lib camera_commands_survive
test app::fold_arms::tests::camera_commands_survive_the_next_pane_viewport_install ... FAILED
panicked at src\app\fold_arms.rs:214:13:
the next install kept the tilt
```

After the change:

| Command | Result |
| --- | --- |
| `cargo test --lib --no-fail-fast` | 1558 passed, 0 failed, 14 ignored |
| `cargo build --bin turnstone` | built |

Headed run on a fresh `TURNSTONE_ROOT`, window 1280x752 logical on a 2x
display, `RESULT ok`, 310 presented frames, 3 captures, none blank:

```text
resize 1280 752
settle 30
key escape
open mere://alpha
settle 10
open mere://beta
settle 10
open mere://gamma
settle 120
act id:view:fit
settle 30
capture 01_top_down
act Toggle isometric view
settle 30
capture 02_isometric
act Orbit left
settle 10
act Orbit left
settle 10
act Orbit left
settle 30
capture 03_orbited
```

| Capture | Digest | Seen |
| --- | --- | --- |
| `01_top_down` | `489e5115f1d50f81` | flat layout |
| `02_isometric` | `f4aecc4303714ebb` | the same layout, vertically foreshortened |
| `03_orbited` | `b70f05c6666be205` | foreshortened and rotated about the vertical |

In the README capture session on 2026-11-30, before the change, a capture 60
frames after `Toggle isometric view` matched the one before it, and of three
`Orbit left` calls one moved the picture.
