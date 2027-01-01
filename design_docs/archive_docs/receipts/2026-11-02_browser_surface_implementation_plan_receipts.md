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

## 2026-12-30: typed Servo Click

Local evidence: `Code/testing/turnstone/2026-12-30-servo-actions` on
iMac-M4 and O-PC. Turnstone base `9889d16a`, Graft `9a93005e`, Inker
`ea63b87a`, Cambium `177190bf`, Servo 0.9.0. The manifest features stay
host-owned. The Mac binary SHA-256 was
`134ead4cfd39c5d035bf6f68b7e86267cdfcc89fd15094a6658c5edd435536b3`.

- `authored-typed`: unchanged `cue_ui_mixed.scn`. `typed`: same binary
  and scenario with observations, lint pairs and VoiceOver stops. Both
  passed the original checks, four nonblank captures and teardown. All
  four VoiceOver stops read heading, field, button and paragraph in order.
  Both split states also read the retained heading. The inspector walk
  reached chrome. All four native lint pairs completed.
- With AXPress on the button, one VO-Space after the last capture sent
  one Click through Graft and one into Servo's script queue for tree
  `879211fb-8799-5492-9a31-95a35c05a192`, node 23. The loopback server
  saw one result request with `clicks=1`. The button retired. VoiceOver
  read the result heading, one click and the retained heading. It was
  off again at exit. Its immediate phrase was still “no action available
  button”. That phrase did not describe the action's delivery.
- `retained-button`: separate comparison at the inspector stop on the
  same binary. A local fixture kept the button instead of navigating
  and reported each event. Two VO-Space presses and a direct AXPress
  produced three matched dispatch pairs, three untrusted DOM clicks
  and counts 1, 2, 3. AXPress returned success (0). The misleading
  phrase did not recur here. This does not establish its cause.
- `python3 scripts/check-cue-mixed-a11y.py typed --dispatch-log typed/stdout.log`
  matched both events. Controls rejected an absent, duplicate, mistargeted
  or undelivered action. The previous no-action captures fail the updated
  button check. A separate fixture checked disabled and ARIA-disabled
  buttons, fieldset inheritance with the first legend exception, enabled
  and disabled links and an input without a typed editing action.
- Windows supplier tests: Graft 22 passed, one unrelated ANGLE hardware
  test ignored. Inker 14 passed with the host's Servo features and
  existing ICU and layout patches. On both macOS and Windows, 84 focused
  Turnstone tests plus the native lens action and retirement test passed.

## 2026-12-31: navigation feedback

Local evidence: `Code/testing/turnstone/2026-12-31-vo-retirement` on
iMac-M4 and O-PC. Turnstone base `80681fbc`, Servo 0.9.0, Metal. For
both comparison arms use the typed Inker adapter `ea63b87a`, rather
than the older adapter in the base commit's resolution.

- `before`, Graft `9a93005e`: the same single click and navigation as
  above. The immediate phrase varied: this time VoiceOver offered to
  click the departed button. AX focus passed through the host group
  back to AXUnknown. All four snapshots fail the new focus check.
- `webarea` and `paired` used local sources. `authored-fixed` and
  `fixed` used Graft `3c276eb2` from main, binary SHA-256
  `70842bcb684a5ddee9372827cfe8ee5dcabf66024052c66c71729c0ae4b5bf1a`.
  The unchanged mixed script and the instrumented walk each passed
  with four nonblank captures. Both recorded the two 240-frame busy
  waits before the split. The walk had four paired native lint checks,
  four ordered readings of the Servo controls and text, and reached
  both chrome and retained content.
- All three corrected VoiceOver runs answered VO-Space with “web
  content”. In `fixed`, AX focus moved from the host group to the
  replacement AXWebArea. The previous button stopped resolving. VO-F3
  did not name the web area. With the cursor still there, VO-Shift-Down,
  VO-Right, VO-Shift-Down, VO-Right read the top of the result, group,
  result heading and one click. The retained heading was still readable.
  VoiceOver was off again at exit.
- `python3 scripts/check-cue-mixed-a11y.py fixed --dispatch-log fixed/stdout.log`
  matched one typed dispatch pair to the original button. One loopback
  result request carried `clicks=1`. The local checks rejected 17 broken
  inputs, including stale graft, duplicate web area and duplicate press.
  Turnstone on Mac and Windows: 85 focused tests passed on each.
  Windows Graft: 23 passed, one unrelated ANGLE hardware test ignored.

## 2027-01-01: web area name

Local evidence: `Code/testing/turnstone/2027-01-01-vo-title` on iMac-M4
and O-PC. Turnstone base `165c16814`, same resolution on both machines.
Metal binary SHA-256
`4c95ba2c5f35cc97cba92c84e5366dc57cf30b7ad11df65ee406a68d6a2b899c`.

- The previous run failed the name check four times. With the title
  alone (`changes`), VO-F3 still answered “is in the VoiceOver cursor”
  at three sampling delays. In the separate AppKit and WebKit controls
  (`matrix`), VO-F3 named the web areas. All four title-only captures
  failed the macOS viewport check.
- `authored-fixed` ran the unmodified mixed script. `fixed` added
  capture barriers and paired lint checks for real VoiceOver. Each
  passed with four nonblank captures and the two existing 240-frame
  busy waits. The ordered heading, field, button and paragraph were
  readable at all four stops. Chrome and retained text stayed reachable.
- VO-F3 correctly identified the paragraph while the cursor was still
  in it. Returning from the retained pane to keyboard focus gave
  “Servo A web content is in the VoiceOver cursor”. After VO-Space
  it gave “Servo A | result= | clicks=1 web content is in the VoiceOver
  cursor”. Each page had one focused AXWebArea. Keyboard interaction
  reached the result heading and a click count of one.
- `scripts/check-cue-mixed-a11y.py fixed --dispatch-log fixed/stdout.log`
  matched one typed click to the original button. One result request,
  old button retired. The local checks rejected 21 broken inputs.
  Turnstone: 86 focused tests passed on each OS, including preservation
  of named and actionable scroll views.
- Separate loopback control `retitle`, same binary: VO-F3 followed
  `document.title` (“North Shore”) and a direct text change (“Harbour
  report”). Removing the title left just “web content” despite the
  window retaining its previous title. Recreating it gave “Restored
  title”. VoiceOver was off again after both automated walks.
