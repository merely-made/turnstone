# Scenario fixtures

Packs the scenarios and tests install as participants.

## Native scenario inputs

Use a fresh disposable profile, capture directory and environment for each
run. The exceptions are the two halves of the browsing trail, which use
one saved session. Keep fixture servers alive until Turnstone has exited.

- From `scripts/scenario_fixtures.py`, merge the environment yielded by
  `pages("browsing_trail")`, `pages("page_reading")` or `pages("linked_records")`
  into the child environment. These serve local pages on loopback. The
  linked-record case also supplies the matching ontology and JSON-LD type.

  Pass `trail_members(session_directory, origin)` from the first save to
  `browsing_trail_relations`. The two equal addresses must be distinct members.
- Use `browser_zoom_server.ps1` for the long article on port 43118, as in
  `../run_reader_appearance.ps1`. For proxy, PAC and name lookup behavior
  use `scripts/check_network_settings.py`, which checks the requests too.
- Launch `rung6_session_labels` offline with `https://example.com/` as the
  startup address so the session derives its first label from that visit
  rather than the demo graph.
- For MP7c call `second_viewer` on a **disposable copy** of the mod fixtures.
  For the engine-pack scenarios build `turnstone-smolweb-pack` beside
  Turnstone and wrap the process in `smolweb_pack(exe, env, scratch, live_install=...)`.
  Use live installation for `smolweb_engine_pack` and preinstallation for
  `smolweb_pack_settings`. The live run waits for CLI completion at both
  capture boundaries, not a fixed delay.

## Guest fixtures

- [browser_servo](browser_servo/README.md) contains the real upstream Servo
  two-view input/navigation and orientation fixture for
  [browser_servo_windows.scn](../browser_servo_windows.scn). Its host receipt
  additionally checks the configurable shared process profile, actual host-device
  textures and zero active views/cached frames. Source grammar alone does not
  qualify this engine.

- `trail_keeper.lua` — a rung-1 control script (the piccolo lane).
- `app_core_guest.wasm` — an `app-core` component (the envelope lane), built
  from mere's `crates/script/app-host/guest`. Rebuild it with:

  ```
  cd <mere>/crates/script/app-host/guest
  cargo build --target wasm32-wasip2 --release
  cp target/wasm32-wasip2/release/app_core_guest.wasm <turnstone>/scenarios/fixtures/
  ```

  It is committed so the wasm lane's receipts run on any checkout without a
  wasm toolchain. mere's own `app-host` tests build it from source, so a WIT
  change that breaks it fails there first.
