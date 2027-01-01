# User-agent taxonomy receipts

## 2026-12-31. Live Genet windows on T-PC

Turnstone 89e4ca83284f978881f75f7dcd38cff95e339054 in
`worktrees/turnstone-standards-publish`. The source patch under `src` has
SHA-256 e30433ec32c0daf60d878d681806aa4afeb6bede1f3dbd7a7444ca1b800f7561.
The first integration build used a local path overlay of Genet
03e0c9c020b73758b9b59bac9be037ac9569d0e7 plus components patch
6ff64914ad40fd908e03d2769e29fdb2bb609f2db44b304a32239751593a4e27.
The overlay and logs are in `Code/testing/genet/window-followup-1231`.
The binary had SHA-256 8b47b75e54f49ce31cec3881a2bfb4ab4111ed6e039366e4705036ff984487ac.

Ran `cargo test -p turnstone --lib --features scripted-webgl -- opened_windows`
and `cargo build -p turnstone --bin turnstone --features scripted-webgl`
with local-genet.toml and engines.toml. Both focused tests passed.
The latter config optimizes the script engines and parsers in a debug
build. The watchdog stayed at ten seconds. desktop.sh and run.py use a
private Wayland desktop, Vulkan software rendering, an empty test profile
per run, and a loopback server on two origins. The script verifies the
engine, chooses the site setting, clicks Continue, then clicks Approve
under Open them. Welcome requires the expected sender, origin and data.

| Run | Result |
| --- | --- |
| child1 | Interrupted after the login request. Exit 143. |
| child2, child3 | Vano without engine optimization stalled after the login request, including a run without other builds. |
| child4 | Vano displayed the live tile and closed it. The graph kept the closed child selected. The Welcome assertion failed. |
| child5 | After restoring the opener, Vano passed. 147 presentations, four nonblank captures. |
| child6 | Bole stalled under concurrent build load after the login request. |
| child7 | The same Bole binary passed in isolation. 147 presentations, four nonblank captures. |
| ask1 | Vano showed the actions for opening, copying and keeping a link. Zero login requests. |
| block1 | Vano stayed on the original page without the action list. Zero login requests. |

The last two checks include visual inspection of child.png and a count of
requests in desktop.log. Both runs presented 129 frames with three nonblank
captures. Each successful sign-in fetched the start and login pages once
apiece. This checks a local test service, with no real accounts.

### Published Genet

Repeated the two tests and the build with Genet
f67285140fb8b900cfbbd04119b04207237fe718 from main, without the path
overlay. The test resolution had SHA-256
963fda830b726c82d22745ffd4e1c1e863bec9a42a9155eaf72d9f66d7916a80.
Both tests passed with each configuration. With engines.toml the binary
had SHA-256 ed5b75585f03f10b771ee069ceddb755c024d2134cef4b0e3265a11c4c7301fe.
The final-vano run stopped after the start request (exit 143).
final-vano2 passed. Both final-bole and final-bole2 missed the ten-second
deadline after the login request, including a run without a competing
build. The earlier miss under load cannot be attributed to load alone.

For runtime.toml, also set dev opt-level 2 for boa_ast, boa_string,
boa_interner, genet-runtime, genet-scripted, genet-documents and
genet-scripted-dom. The binary had SHA-256
bf3bf81acb158bb764d561037df58e1366f66fbd903637fb72556edf280f6e28.
The watchdog and scenarios were unchanged. This was a local build
configuration. The repository's profiles are unchanged.

| Run | Presentations | Nonblank captures | Login requests | Observed |
| --- | ---: | ---: | ---: | --- |
| rt-bole | 147 | 4 | 1 | Approve returned to Welcome |
| rt-vano | 147 | 4 | 1 | Approve returned to Welcome |
| rt-ask | 129 | 3 | 0 | Link actions visible |
| rt-block | 129 | 3 | 0 | Original page still visible |

Each run fetched the opener once. The captures, server logs, scenarios,
two build logs (published1 and runtime-build) and local Cargo configs
are under the same T-PC evidence directory. These are Linux desktop
results for a first child. The child's lifetime still depends on the
opener session. Further child tiles from a remote guest remain open.

## 2026-12-31. A third site under D28

T-PC, Code/worktrees/browser-windows-1231/turnstone, starting at
14d2dd9084ff29a110193bbd26b1ddaa169bce98. Evidence in
Code/testing/genet/window-groups-1231. The earlier runtime.toml
optimization settings and local-genet.toml overlay came from
Code/testing/genet/window-followup-1231. The local Genet patch was
suite.patch on f67285140fb8b900cfbbd04119b04207237fe718.

With the overlay, the scripted-webgl library filters opened_windows
and app::filtering:: passed all 16 selected tests. The blocked POST
test checks both the Report label and which rule stopped delivery.
See overlay.log. The local lock had SHA-256
542dbe3dbd00d9c382ad73415f8d3d19b0f79fc5c595e540e58a6ca5ef27bd99
and the Turnstone binary had SHA-256
d6b0ebfe7027d9080c81082dd81fde306fd00a5efdcb1b196dd96e764298341b.

desktop/desktop.sh and run.py use a private Wayland desktop, software
Vulkan, a new profile each time and test pages on loopback. The program
opens 127.0.0.1, clicks Continue to reach localhost, then Next to open
127.0.0.2. The first two sites get Open them separately. The callback
on each checks both the source window and the sender origin. Verify
closes the third tile and reveals Code verified on the second. Approve
closes the second and reveals Welcome on the first. The tests assert
both results in the accessibility tree. The captures show different
addresses and the expected controls. Each page was fetched once per
run. The synthetic service returns 404 for the favicon.

| Overlay | Engine | Frames | Nonblank captures | Result |
| --- | --- | ---: | ---: | --- |
| nested1 | Vano | 204 | 6 | Welcome |
| nested2 | Bole | 204 | 6 | Welcome |

### After the sandbox correction

overlay2.log uses Genet suite2.patch, the source in
b5d491af120dd3dfffe8460692209c8cb2fe110c. The same 16 tests passed.
Same overlay resolution, binary SHA-256
fbbc8b09deae693f5847863925d0069c04d8cfec8a1021f60c7fdd5d60dc0a36.

In desktop/independent/, Retire asks the first page to close itself.
The second page can open the third only after its opener becomes null.
Verify asks the second page to close too. Check can display Independent
only if the third page sees a null opener. The last assertion reads
Independent in the accessibility tree. Each successful run fetched
the three documents once each. The watchdog stayed at ten seconds.

| Run | Engine | Frames | Nonblank captures | Last observation |
| --- | --- | ---: | ---: | --- |
| retire1 | Vano | 220 | 7 | Independent |
| retire2 | Bole | 113 | 2 | Missed the deadline after login |
| retire3 | Bole | 113 | 2 | Missed the deadline after login |
| retire4 | Bole | 169 | 4 | Missed the deadline after verify |
| retire5 | Bole | 220 | 7 | Independent |

The misses coincided with other builds. The later success on the
same binary leaves the startup variance unresolved.

### Main dependency check

Updated the ordinary local lock from f6728514 to b5d491af, keeping the
original resolutions of the unrelated syn and windows-sys edges in
data-encoding-macro-internal and os_pipe. The resulting 50 Genet source
changes are the only difference from turnstone-initial.lock. No path
overlay. With lock SHA-256
b61033ca763bfbc6d58bb3be65db9b8511ccdde062fd56f542c6da43a826b285
all 16 tests passed. The scripted-webgl binary had SHA-256
75a277e1362bed3b16d1b230599c16e200728b58c79aec4f714ee0646cae8ba2.
See published.log. Under desktop/independent, published1 (Vano) passed
with 220 frames and seven nonblank captures. published2 (Bole) fetched
verify but missed the same ten-second presentation deadline after
169 frames and four nonblank captures.
