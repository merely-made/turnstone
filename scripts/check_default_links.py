#!/usr/bin/env python3
"""Enforce the selected package's engine/service composition with Cargo's target tree.

Workspace metadata unifies Turnstone features requested by the Windows sandbox
helper. `cargo tree -p turnstone -e normal --target ...` selects the application
and platform being shipped, omitting dev/build edges and unrelated workspace roots.
"""
import argparse
from collections import deque
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Consumers opt in to these implementations; keeping a package in Cargo.lock
# (which resolves all optional features) does not mean it is compiled or linked.
OPTIONAL = {
    "sky": {"turquet"},
    # Native output remains opt-in. The practice pane decodes local files by default.
    "audio": {"firewheel", "cpal"},
    "authoring": {"knot-editor"},
    "inference": {"distillery"},
    "servo": {"servo", "graft-engine", "grafting-servo"},
    "weld": {"welding", "weld-engine", "cef"},
    # `grafting` is deliberately absent: it is the shared-texture import under
    # Cue and the default build links it (Mark, 2026-11-13: "Grafting is plumbing").
    "scry": {"scrying", "scrying-engine", "webview2-com"},
    "nomadnet": {"retinue", "tulle", "radio-hand", "outrider", "sennet", "tucket"},
    "wasm": {"app-host"},
    "piccolo": {"genet-didge"},
}
REQUIRED = {
    "audio": {"firewheel", "redshank-playback/native"},
    "authoring": {"knot-editor"},
    "peers": {"mere-transport", "graphshell-host/native"},
    "inference": {"distillery"},
    "workshop": {"mere-athanor/workshop-worker", "mere-athanor/workshop-native"},
    "endpoint-process": {"graphshell-host/native"},
    "sky": {"turquet"},
    "nomadnet": {"retinue"},
    "piccolo": {"genet-didge"},
    "wasm": {"app-host", "wasmtime"},
    "servo": {"servo", "graft-engine"},
    "weld": {"weld-engine"},
}
FORBIDDEN = {"murm-i2p", "emissary", "arti-client", "arti"}
PEER_TRANSPORT = {"mere-transport", "mere-p2panda-net", "p2mere-net", "murm-overlay", "iroh", "mere-webrtc-carrier", "murm-webrtc"}


def parse_tree(text):
    """Keep every edge. Cargo prints a repeated subtree once and marks later edges (*)."""
    edges = {}
    stack = []
    root = None
    for line in text.splitlines():
        match = re.fullmatch(r"(\d+)(.+)", line)
        if not match:
            raise ValueError(f"unexpected cargo tree row: {line!r}")
        depth = int(match[1])
        node = match[2].removesuffix(" (*)").removesuffix(" (command-line)")
        if depth > len(stack) or (depth == 0 and root is not None):
            raise ValueError(f"unexpected depth in cargo tree: {line!r}")
        del stack[depth:]
        edges.setdefault(node, set())
        if stack:
            edges[stack[-1]].add(node)
        else:
            root = node
        stack.append(node)
    if root is None:
        raise ValueError("empty cargo tree")
    return root, edges


def name(node):
    return node.split(" ", 1)[0]


def package_features(edges):
    packages = {}
    for node in edges:
        match = re.fullmatch(r"(\S+) v.+ \[([^]]*)\]", node)
        if not match:
            raise ValueError(f"expected package with resolved features: {node!r}")
        packages.setdefault(match[1], set()).update(filter(None, match[2].split(",")))
    return packages


def paths_matching(edges, start, matches, skip_edge):
    """Return a shortest witness for each matching node reachable along allowed edges."""
    queue = deque([start])
    parents = {start: None}
    while queue:
        node = queue.popleft()
        if matches(node):
            path = [node]
            while parents[path[-1]] is not None:
                path.append(parents[path[-1]])
            yield list(reversed(path))
        for child in sorted(edges[node]):
            if child not in parents and not skip_edge(node, child):
                parents[child] = node
                queue.append(child)


def unexpected_routes(tree, guarded, owners):
    root, edges = tree
    paths = paths_matching(edges, root, lambda node: name(node) in guarded,
                           lambda parent, child: parent == root and name(child) in owners)
    return ["unexpected dependency path: " + " -> ".join(map(name, path)) for path in paths]


def check_coop_features(tree, selected):
    """In the inverse feature tree, each child explains who enabled its parent."""
    root, edges = tree
    if name(root) != "graphshell-host":
        raise ValueError("expected the inverse graphshell-host feature tree")
    coop = 'graphshell-host feature "coop"'
    native = 'graphshell-host feature "native"'
    service_requests = {f'turnstone feature "{f}"' for f in selected & {"peers", "endpoint-process"}}

    def admitted(parent, child):
        if name(parent) == "turnstone":
            return True  # The first Turnstone row identifies the request.
        if parent == native and child in service_requests:
            return True
        return parent == coop and child.startswith("turnstone v")

    failures = []
    for feature in ("native", "webrtc-join"):
        start = f'graphshell-host feature "{feature}"'
        if start not in edges:
            failures.append(f"invited graphs require {start}")
            continue
        for path in paths_matching(edges, start, lambda n: name(n) == "turnstone", admitted):
            failures.append("unexpected feature activation: " + " <- ".join(path))
    return failures


DESKTOP_MOD_HOSTS = {
    "authority-host": {"wasmtime", "wasmtime-wasi"},
    "document-host": {"wasmtime", "wasmtime-wasi"},
    "command-packs": {"document-host"},
    "mod-host": {"authority-host", "block-host", "document-host", "wasmtime", "wasmtime-wasi"},
}


def wasm_routes(tree, selected, target):
    root, edges = tree
    owners = set()
    failures = []
    if not target.startswith("wasm32-"):
        owners.update(DESKTOP_MOD_HOSTS)
        mods_link_runtime = False
        for dep in edges[root]:
            host = name(dep)
            if host not in DESKTOP_MOD_HOSTS:
                continue
            failures.extend(unexpected_routes((dep, edges), {"wasmtime"}, DESKTOP_MOD_HOSTS[host]))
            if host == "mod-host":
                mods_link_runtime = any(paths_matching(edges, dep, lambda n: name(n) == "wasmtime",
                                                       lambda _parent, _child: False))
        if not mods_link_runtime:
            failures.append("desktop mod-host must link wasmtime")
    if "wasm" in selected:
        owners.update({"app-host", "wasmtime"})
    return failures + unexpected_routes(tree, {"wasmtime"}, owners)


def peer_routes(tree, packages):
    root, edges = tree
    selected = packages["turnstone"]
    owners = set()
    failures = []
    host = next((dep for dep in edges[root] if name(dep) == "graphshell-host"), None)
    if host and "coop" in packages["graphshell-host"]:
        owners.add("graphshell-host")
        failures.extend(unexpected_routes((host, edges), PEER_TRANSPORT, {"mere-transport", "murm-webrtc"}))
        if not any(name(dep) == "mere-transport" for dep in edges[host]):
            failures.append("invited graphs require graphshell-host -> mere-transport")
    else:
        failures.append("invited graphs require turnstone -> graphshell-host/coop")
    if "authoring" in selected:
        # Knot enables its peer assembly for the blob evidence store. Cargo
        # also shares that assembly with Turnstone's knot-composition dependency.
        owners.update({"knot-editor", "knot-composition"})
        for dep in edges[root]:
            if name(dep) == "knot-composition":
                failures.extend(unexpected_routes((dep, edges), PEER_TRANSPORT, {"knot-sync"}))
    if "peers" in selected:
        owners.update({"mere-transport", "commons-spine", "gemot", "mere-moot", "murm-sync", "mien"})
        if not any(name(dep) == "mere-transport" for dep in edges[root]):
            failures.append("peers must link mere-transport directly for Places and sharing")
    if "inference" in selected:
        owners.add("distillery")
    return failures + unexpected_routes(tree, PEER_TRANSPORT, owners)


def violations(tree, packages, target):
    if name(tree[0]) != "turnstone":
        raise ValueError("expected the selected Turnstone package")
    selected = packages["turnstone"]
    failures = wasm_routes(tree, selected, target) + peer_routes(tree, packages)
    if "servo-media-player" in packages and not selected & {"audio", "servo"}:
        failures.append("servo-media-player requires audio or servo")
    for feature, required in REQUIRED.items():
        if feature not in selected:
            continue
        for expected in sorted(required):
            package, _, supplier_feature = expected.partition("/")
            if package not in packages or (supplier_feature and supplier_feature not in packages[package]):
                failures.append(f"{feature} must admit {expected}")
    for feature, names in OPTIONAL.items():
        if feature not in selected:
            failures.extend(f"{name} requires {feature}" for name in sorted(names & packages.keys()))
    if ("webrtc-session" in packages.get("graphshell-host", set())
            and not selected & {"peers", "endpoint-process", "authoring", "inference"}):
        failures.append("graphshell-host/webrtc-session requires a peer-capable service")
    for feature in {"workshop-worker", "workshop-native"} & packages.get("mere-athanor", set()):
        if "workshop" not in selected:
            failures.append(f"mere-athanor/{feature} requires workshop")
    failures.extend(f"{name} is not admitted" for name in sorted(FORBIDDEN & packages.keys()))
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--features")
    parser.add_argument("--online", action="store_true", help="allow Cargo to fetch missing sources")
    parser.add_argument("--target", help="target triple; defaults to the active toolchain host")
    parser.add_argument("--expect", action="append", default=[])
    parser.add_argument("--expect-feature", action="append", default=[], metavar="PACKAGE/FEATURE")
    args = parser.parse_args()
    target = args.target
    if not target:
        version = subprocess.check_output(["rustc", "-vV"], text=True)
        target = next(line.split(": ", 1)[1] for line in version.splitlines() if line.startswith("host: "))
    command = ["cargo", "tree", "--manifest-path", str(ROOT / "Cargo.toml"), "-p", "turnstone", "--target", target, "--prefix", "depth"]
    if not args.online:
        command.append("--offline")
    if args.features:
        command += ["--features", args.features]

    def cargo_tree(*options):
        result = subprocess.run(command + list(options), capture_output=True, text=True, encoding="utf-8")
        if result.returncode:
            raise SystemExit(result.stderr)
        return parse_tree(result.stdout)

    tree = cargo_tree("-e", "normal", "--format", "{p} [{f}]")
    packages = package_features(tree[1])
    failures = violations(tree, packages, target)
    if "graphshell-host" in packages:
        inverse = cargo_tree("-e", "normal,features", "-i", "graphshell-host", "--format", "{p}")
        failures.extend(check_coop_features(inverse, packages["turnstone"]))
    failures.extend(f"expected {name} is absent" for name in args.expect if name not in packages)
    for expected in args.expect_feature:
        package, feature = expected.split("/", 1)
        if feature not in packages.get(package, set()):
            failures.append(f"expected {expected} is absent")
    print(f"{target}: {len(packages)} package names; Turnstone features: {','.join(sorted(packages['turnstone']))}")
    for failure in failures:
        print("FAIL: " + failure)
    if not failures:
        print("PASS: optional implementation boundaries")
    raise SystemExit(bool(failures))


if __name__ == "__main__":
    main()
