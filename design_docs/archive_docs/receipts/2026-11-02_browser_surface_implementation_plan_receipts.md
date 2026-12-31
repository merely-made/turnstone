# Browser surface implementation receipts

## 2026-12-30: mixed Servo and VoiceOver

On iMac-M4 (macOS 26.5.1, Metal) use the native Turnstone receiver,
disposable profiles and loopback fixtures. Local evidence and the exact
runner: `Code/testing/turnstone/2026-12-30-voiceover/`. The authored run
uses `scenarios/cue_ui_mixed.scn` unchanged. The observed run adds file
barriers, accessibility snapshots and paired `lint-a11y` markers. Turn on
VoiceOver before opening Servo, read its cursor with the last-phrase
command, and collect the separate macOS accessibility hierarchy. The
probe refuses a populated clipboard. Restore the initial off state before
the app exits. The cursor observations are automated, not human sign-off.

- `before/`, Turnstone `0b42a6ef`: all four native lint checks passed.
  VoiceOver could read both headings. The Servo input, button and body
  text were absent from native navigation. Four reports of the same
  missing field are one regression, not four separate bugs.
- `candidate/`: after adding roles, reading the empty field's AXValue
  crashed in `accesskit_consumer` 0.39.3, `text.rs:732`. The underlying
  valueless run was hidden, but not excluded from range traversal.
- `verified/`, integrated on `6cec8360`: the named input, button and
  text were present at all four checkpoints. Even with the scenario clock
  throttled, native invalidations and immediate resubmission kept the
  window rendering (6,415 frames). VoiceOver's “not responding” messages
  were real stalls. Clipboard feedback, unchanged phrases, hints and
  samples refused by the probe are not evidence of page content or
  additional failures.
- `walk/`: VoiceOver read the heading, input, button and paragraph in
  order. After the last scripted capture the cursor confirmed the navigation
  button. VO-Space left Servo A unchanged; the loopback server received
  no result request. Inker `92a08e1d`, `graft-engine/src/servo.rs`, rejects
  the request, and wgpu-graft `aca95746` does not expose the forwarder.
  The final producer does not claim an unsupported action. This is an
  additional control, not one of the authored script assertions.
- `recheck/`: during the mixed native hold, all 646 sampled publications
  matched the previous tree. Comparing them still cost a median 15.69 ms
  apiece. The document clock was reconstructing a tree on almost every
  wake. The scripted observer now waits for the next presentation rather
  than rebuilding the same tree on every document timer tick.
- `authored-complete/` and `complete/`: integrated on `72d15ecd`,
  Cambium `177190bf`, Servo 0.9.0, same executable SHA-256
  `d0fdd4da3388425e38c7c066525c897982221c9d3933ececb50aa1daab66846e`.
  Both runs passed all original assertions, four nonblank captures and
  teardown. With VoiceOver active, all four lint pairs passed, all AX
  queries returned and the cursor read heading, field, button and paragraph
  in order at each stop, without stalls. Both split states also spoke the
  retained heading. The mixed native sample projected 51 trees for 640
  document pumps. VoiceOver was off again at exit.
- After the last capture VO-Space reported “no action available button”.
  That was **not** a failed navigation. The control offered no AXPress,
  but the server saw one request with `clicks=1`, the old control retired,
  and VoiceOver read the new heading, the click count and the unchanged
  retained heading. This does not demonstrate typed action delivery.
- `python3 scripts/check-cue-mixed-a11y.py <receiving>` checks the existing
  public fixture exports. Controls rejected an invented action, duplicate
  label, missing value, lost paragraph and missing field. Native Servo
  library filters `a11y accessibility pending_wait native_frames servo_updates`:
  84 passed. Raw cursor phrases, independent AX trees, screenshots and
  negative controls remain with the local runs.
