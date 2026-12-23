# Co-op harness: `support/graphshell-coop`

**Date:** 2026-11-11
**Status (2026-11-12):** in progress. H1 to H6 landed on branch `coop/harness`: the first headed baseline receipt on the Fedora ThinkPad is `ok` and verified, with its positive control. H7, the two-machine co-op phases, is unverified since 2026-10-24 and is not brought up by this plan's first pass.

This plan owns the native co-op harness in `support/graphshell-coop`. It came to Turnstone with the reference app at the engine split (Mere `design_docs/mere_docs/implementation_strategy/2026-11-07_engine_split_plan.md`, U6). Its last pass was 2026-10-24. Since then custody isolation (H2, 2026-10-26) made a harness Djinn reach only a custodian it is handed, admission by consent (2026-11-01) made a fresh profile admit no application, and the split put the resident and the seeder in Graphshell `host/`. Two Fedora runs on 2026-11-11 failed on the first two (`Code/testing/engine-split/slice6_u6_door_fedora.md`). The assessment the rulings answer is `Code/testing/engine-split/slice6_u6_harness_assessment.md`.

## Rulings in force

This plan carries out two of Mark's rulings, which live in Mere's engine-split plan and are cited by key (D1 below). Its own decisions are keyed `coop-harness D<n>`.

- `mere:engine-split D129` (2026-11-11): "Repair the harness now, inside U6", over recording the door surface as blocked and closing, and over "pre-seeding consent as a second test-only shortcut". The split stays open until the door surface passes headed.
- `mere:engine-split D130` (2026-11-11), seven rulings, six of them this plan's:
  1. Custody: "Fixture custodian process (Recommended)". A Graphshell `host/` example runs `djinn_custodian::fixture::start` with the packaged grants at consent `none`; Djinn is the production `--features passphrase-fd` build, never in-process custody, handed `--custodian`.
  2. Consent: "Grant written by Graphshell's own code (Recommended)". A `grant` subcommand of `coop_existing_graph` calls the resident's `grant_for(graphshell, declaration(), None)`, and the harness writes its output into the owner settings before Djinn starts. No Python-authored grant, no admit-all mode, no `--grant` flag.
  3. Two repositories: "Turnstone is the root (Recommended)". Graphshell is checked out at the revision Turnstone's `Cargo.lock` pins for graphshell.git and `host/` is built with its own lock `--locked`; both repositories' commits, locks and file sets are recorded and verified. Its "packages both locks share resolve the same" is refined by D2 below.
  4. Machines: "Single-machine baseline mode (Recommended)", with a positive control in the same run (the same viewer with the resident stopped must not reach ready). The two-machine co-op is not brought up now.
  5. Home: "Harness in Turnstone, new Turnstone plan (Recommended)". This plan.
  6. Owner platform: "Owner may be Linux or macOS, any arch (Recommended)", recorded in the receipt.

  The seventh (the custody fixture's S79 receipt note) belongs to Graphshell's document that cites it.

## Decisions

- **D1. The harness carries out engine-split D129 and D130 (Mark, 2026-11-11):** Offered keeping the two rulings as prose under "Rulings in force" or adding a decision that cites them, so the citation is machine-read: "Add a decision that cites them (Recommended)". The rulings stay in Mere's plan; this plan owns carrying them out (phases H1 to H7). Outcome: applies `mere:engine-split D129` and `mere:engine-split D130`.

  Links: area testing · draws on mere:engine-split D129, mere:engine-split D130 · summary This plan owns the co-op harness repair that engine-split D129 and D130 rule.

- **D2. Lock pairing: record the differences, verified (Mark, 2026-11-11):** Evidence: Turnstone `0c1bb869`'s lock and Graphshell `host/Cargo.lock` (unchanged from `893818f6` through `aed944eb`) share 1,710 crates by name and version; 47 are Graphshell's own path packages, and 19 of the other 1,663 resolve differently, in Mere, Genet, Distillery and wgpu-graft, about 12 of them in both the viewer's and the host's graphs. So the ruled assertion would stop every freeze. Offered aligning the locks first, recording the differences verified, or asserting only the custody and door pins: "Record the differences, verified (Recommended)". The receipt lists every shared crate whose resolution differs between the two locks; `verify.py` recomputes the list from both locks and fails if the receipt's list does not match. No assertion that they agree, and `freeze.py` does not stop on a difference. Outcome: refines `mere:engine-split D130` ("assert that shared packages resolve the same").

  Links: area testing · draws on mere:engine-split D130 · plans coop-harness H3, coop-harness H5 · summary The two locks' differences on shared crates are recorded in the receipt and recomputed by the verifier, never refused.

- **D3. GPU: record it instead of requiring Radeon (Mark, 2026-11-11):** Evidence: the Linux worker required exactly one Radeon Vulkan driver for the machine's architecture, so a Linux owner without a Radeon GPU, or on arm64, failed in the worker though D130 admits any Linux owner. "Record the GPU instead of requiring Radeon (Recommended)". The Linux worker accepts any single Vulkan driver, chosen for the one GPU render node, and the receipt names the driver and GPU, as it names the owner platform. Outcome: new.

  Links: area testing · draws on coop-harness D1 · plans coop-harness H4, coop-harness H5 · summary The Linux worker selects and records the one GPU's Vulkan driver rather than requiring Radeon.

## Phases

### H1. Fixture custodian (Graphshell)
`host/ports/mere-resident/examples/coop_fixture_custodian.rs` serves the fixture over a new synthetic passphrase vault for one profile, reading the passphrase from the first line of stdin, and prints its client file. **Done when** it builds `--locked` from `host/` and a production `passphrase-fd` Djinn reaches `custody reached ... in_process=false` through it in a headed run (H6).

### H2. The grant from Graphshell's code (Graphshell)
`coop_existing_graph grant` prints `grant_for` over `graphshell_door::declaration::declaration()`, peer none. **Done when** the worker writes exactly that grant into `applications` of the owner settings before Djinn starts, saves it as `owner-grant.json` with its origin, and the seed and the viewer are admitted under it (H6).

### H3. Two-repository build and freeze
`freeze.py` reads the graphshell.git pin from Turnstone's lock, clones Graphshell at it when the checkout is absent (an existing checkout is only checked), builds the viewer here and Djinn (alone), the seeder and the custodian in `host/`, and records both commits, lock hashes, file sets, Git suppliers, Djinn's resolved features and every shared crate the two locks resolve differently (D2) in `build-inputs.json`. **Done when** a freeze on the run machine passes with no scratch controller and refuses a Djinn resolved with `in-process-custody`.

### H4. Baseline mode and positive control
`run.py --mode baseline` drives the owner worker alone: custodian and Djinn start, seed, the baseline scenario (await `status=ready attached=<chosen>`, switch to the private graph and back, two captures), Djinn stops, then the same viewer, profile and domain as the control. The packet is `RUN/receipt`. **Done when** the control is recorded as failing with `status expected "ready"` in the viewer's own `await-failed` field and no window reaches ready.

### H5. Verifier
`verify.py` gains a baseline branch: custody mode, the grant's origin and its presence in the settings, both repositories' commits and lock hashes against the pin, host files against a Graphshell clone (`--host-repo`), owner OS and architecture (Linux or Darwin, any), the lock differences recomputed from both locks (D2), on Linux the recorded GPU's render node and Vulkan driver in the viewer (D3), the baseline and control receipts, cleanup and the capture review. The co-op branch accepts a Linux owner and checks host inputs when a packet carries them. **Done when** it passes the H6 packet and prints the owner platform, both commits and both lock hashes.

### H6. First headed baseline receipt
**Done when**, on one Linux or macOS desktop with no scratch controller: the harness's entry points freeze both repositories; the receipt is `ok` (resident ready, seed through the door as `graphshell`, viewer at `status=ready attached=<chosen>`, the switch, two captures over 200 by 200 pixels); the positive control fails as expected in the same run; the receipt names its custody mode, the grant's origin, both commits and lock hashes, the lock differences, and the owner's OS, architecture and GPU; `verify.py` passes it; the captures are reviewed whole; README and this plan match the tree.

### H7. Two-machine co-op phases
The Turnstone `direct` workflow passed on two physical Linux Wayland desktops on 2026-11-20, with `verify.py` and whole-capture review. It used production-shaped Djinn with one fixture custodian per desktop, kept alive across both resident starts. The [N2 receipt](archive_docs/receipts/2026-10-28_graphshell_host_plan_receipts.md#2026-11-20-n2-native-co-op-on-t-pc-and-s-pc) records the exact source, locks, devices, and checks. The installed custody and consent boundary remains the same as H6.

The Turnstone `relay` and `recovery` workflows also passed on T-PC and S-PC with the packet verifier and visual review. Each ran on a private LAN relay with a guest network namespace. Recovery withdrew the relay before a save, compared the owner's durable reads, waited for both original endpoints to rejoin, and saved only after an explicit retry. See the [relay and recovery receipts](archive_docs/receipts/2026-11-11_coop_harness_plan_receipts.md#2026-11-20-turnstone-relay-and-recovery). WAN and TLS deployment remain separate checks.

## Findings

- 2026-11-11: a `passphrase-fd` Djinn without `in-process-custody` reaches only the custodian named by `--custodian` (dramatis `crates/dramatis-resident/src/startup_vault.rs`, `open_custody`), and refuses a custodian whose current profile is not `--profile`; the fixture's first profile is the run's profile (`CrossGraphOwner`).
- 2026-11-11: building the examples in the same cargo invocation as Djinn would give Djinn `in-process-custody`, through `mere-resident`'s dev-dependency on itself (`host/ports/mere-resident/Cargo.toml`, dev-dependencies). `cargo tree --edges normal,build --depth 0 --format '{f}'` resolves `cxf,default,passphrase-fd,personal-sync`; with dev edges it adds `in-process-custody`. Djinn is built alone and the freeze checks the first.
- 2026-11-11: the two locks did not resolve their shared packages the same at Graphshell `9cd48e19` (host/Cargo.lock unchanged since `893818f6`) against Turnstone `0c1bb869`: 19 of 1,663 shared resolved packages differ (Mere `a9a125f2` against `325b0083`, Genet `3fa3ec62` against `7c6ffc87`, Distillery `8908f7e4` against `30bf5510`, wgpu-graft `67ebcc41` against `34af2599`). The shared custody pins agree (Armillary's `djinn`, Dramatis `30e9cc97`). Recorded rather than refused (D2).
- 2026-11-12: the viewer's `await` expiry is a receipt field, not a failure: a control that never reaches ready exits 0 with `ok` true, so the control is judged on `status`, `attached` and `await-failed` (`verify.py`, `never_ready`).
- 2026-11-12: the `existing-graph` capture shows the sessions column clipped at its top edge (too short for two entries); layout, not the door, and not fixed here.
- 2026-11-12: the `control-not-ready` capture (resident stopped: "Connecting to resident", "transport failed: Connection refused (os error 111)", Retry) still offers "Use this graph for co-op" with no graph attached; viewer state, not the door, and not fixed here. Evidence: `Code/testing/turnstone/2026-11-11_engine_split_headed/fedora/run3/` (`capture-review.json`).

## Progress

- 2026-11-11: plan opened. H1 and H2 committed in Graphshell; H3 to H5, the README and this plan committed in Turnstone on `coop/harness`. Not yet run.
- 2026-11-12: H6 landed. Fedora ThinkPad, Turnstone `534e774c` with Graphshell `aed944eb`: the receipt is `ok`, the positive control failed as expected in the same run, and `verify.py` passed (`Code/testing/turnstone/2026-11-11_engine_split_headed/fedora/run3/`). Four harness bugs found on the way were fixed in their own commits (`c8ab2255`, `83125ebf`, `6a656b0e`, `534e774c`). Evidence is in [the receipts file](archive_docs/receipts/2026-11-11_coop_harness_plan_receipts.md).
- 2026-11-12: reviewer finding fixed on `coop/measured`: `custodian_launches` is counted in `Resident.start_custodian` (reported by the final `stop`, summed across workers in the cohort path) and `all_owned_processes_stopped` is derived from the measured `cleanup.json` `remaining`, in both the baseline and the two-machine cohort path (a new worker `remaining` call; the cohort `run.py` now writes `cleanup.json`). `verify.py` asserts the launch count (1 baseline, 4 cohort) and binds the flag to `cleanup.json` in both. `run3` (produced by `534e774c`) still passes the new baseline `verify.py`; edited copies (launches 2, non-empty remaining, flag disagreeing with `remaining`) are rejected. The cohort path is not exercised: no cohort packet exists and neither `run.py` was re-run on the ThinkPad.
- 2026-12-23: "Use this graph for co-op" is dimmed and carries `aria-disabled` while no graph is attached or a co-op request is running (the 2026-11-12 `control-not-ready` finding). A press there still does nothing. Unit-tested; not run headed.
