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
