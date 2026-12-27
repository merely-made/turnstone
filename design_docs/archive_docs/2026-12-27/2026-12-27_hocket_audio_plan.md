# Hocket and Redshank on one output

**Closed 2026-12-27.** Implemented for desktop playback with the `audio` feature.

[Step 8 of embedded Hocket](https://github.com/merely-made/woodshed/blob/main/design_docs/archive_docs/2026-12-27/2026-12-24_embedded_hocket_plan.md#8-turnstone-as-the-second-host)
asks Turnstone to play an episode and a loop together. The existing desktop
`audio` feature owns native playback. Opening a browser or restoring an idle
episode should leave the device asleep.

## Plan and done conditions

- [x] Give the shell a lazy `AudioHost` in `src/audio.rs`. In
  `src/redshank_host/lazy_playback.rs` keep the fetch handle, retained voice
  reader, settings and wake. Use `PlaybackRuntime::mount` and service its
  writer requests on the UI thread. Carry the output across model changes.
  Verify first use, reopen, device refusal and passive controls.
- [x] Admit `SurfaceSourceShape::None` only for `Fixed(Application)` in
  `src/contributed_surface`. Keep schema matching for external payloads.
  Register `hocket.recorder` and expose **Open Hocket** in the palette.
  In `src/hocket.rs` give each retained pane its own borrowed engine and
  project requests. Test rejection of foreign sources and reuse of the pane.
- [x] Service both mounts before one graph update. Keep audio moving without
  pointer events. Test the real episode decoder and the retained recorder on
  one offline stereo output. Distinguish both signals, then retire the pane
  and check the surviving episode and stream generation.

## Findings (2026-12-27)

The [shared output test](../../../src/audio/tests.rs) decodes a left-channel
episode and adds a centered drum loop through Hocket's retained controls.
The right channel contains drums and the difference between the channels
contains the episode. Both signals occur in the same frames. Closing Hocket
leaves the episode playing on the original stream generation.

[Player tests](../../../src/redshank_host/startup_tests.rs) cover lazy opening
and saved controls. [Project tests](../../../src/hocket/projects.rs) cover saving,
reopening and rejecting a stale file choice. The workspace stores the pane
descriptor. Project audio lives in the chosen `.hock` file.

The playback check uses an offline stereo output. Listening on a device
and testing native dialogs in a desktop session remain separate checks.
Turnstone opens output only, so microphone recording is unavailable.

The full library test build exceeded the memory limit during code generation.
The focused tests exclude unrelated tests in a separate copy. The dependency
boundary check reports the same findings as the upstream baseline.

## Progress

- 2026-12-27. Moved Redshank to the [shared output](../../../src/audio.rs),
  registered [Hocket](../../../src/hocket.rs) and verified playback together.
