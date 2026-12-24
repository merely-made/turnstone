#!/usr/bin/env python3

import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess

CLI_DESCRIPTION = """Build and package the read-only viewer, enforcing R157's delivery caps.

The viewer ships one artifact, `webgl2/` (the WebGL2 presenter, built without
Classic Vello), to every browser, and `mount.js` loads it whatever the browser's
WebGPU support (Mark, 2026-11-08, after the WebGL2 receipts: host plan, T7). The
WebGPU route artifact (`webgpu/`, with Classic Vello) is an opt-in comparison
build, `--with-webgpu`, loaded only by an explicit `?render_backend=webgpu`. An
artifact's Wasm and glue are held to the unchanged caps.
The physics Worker module (`physics/`, one for both routes) is built beside
them and held to its own cap.
"""


CAPS = {"wasm": 3670016, "glue": 20480, "mount": 8192, "history": 131072,
        "physics": 655360}
ARTIFACTS = {
    "webgl2": ["presentation-webgl2", "without-table-layout",
               "physics-worker-default", "page-controls", "without-scenarios"],
}
WEBGPU_COMPARISON = {
    "webgpu": ["presentation-webgpu", "without-table-layout", "physics-worker-default"],
}
ENGINE = ["physics-engine"]


WASM_OPT_FLAGS = ["-Oz", "--converge", "--enable-bulk-memory", "--enable-nontrapping-float-to-int",
                  "--enable-sign-ext", "--enable-mutable-globals", "--enable-reference-types",
                  "--enable-multivalue", "--enable-simd"]


VIEWER_CFG = ["--cfg", "genet_no_form_patterns", "-C", "target-feature=+simd128"]


def viewer_rustflags():
    env = dict(os.environ)
    encoded = env.get("CARGO_ENCODED_RUSTFLAGS")
    if encoded is not None:
        present = encoded.split("\x1f")
        for flag, value in zip(VIEWER_CFG[::2], VIEWER_CFG[1::2]):
            if value not in present:
                encoded = "\x1f".join(filter(None, [encoded, flag, value]))
        env["CARGO_ENCODED_RUSTFLAGS"] = encoded
        return env, []
    return env, ["--config", "target.wasm32-unknown-unknown.rustflags=" + json.dumps(VIEWER_CFG)]


def optimize(args, wasm):
    if not args.wasm_opt:
        return None
    command = [args.wasm_opt, *WASM_OPT_FLAGS, str(wasm), "-o", str(wasm)]
    subprocess.run(command, check=True)
    return command


def build_physics_worker(args, web, target, out, assets, commands):
    command = [args.cargo, "build", "--profile", "viewer",
               "-p", "graphshell-physics-worker", "--target", "wasm32-unknown-unknown",
               "--target-dir", str(target), "-j1"]
    if args.offline:
        command.append("--offline")
    subprocess.run(command, cwd=web, check=True)
    commands["physics"] = command
    raw = target / "wasm32-unknown-unknown/viewer/graphshell_physics.wasm"
    physics_out = out / "physics"
    physics_out.mkdir(parents=True, exist_ok=True)
    subprocess.run([args.wasm_bindgen, "--target", "web", "--remove-name-section",
                    "--out-name", "graphshell_physics", "--out-dir", str(physics_out), str(raw)],
                   check=True)
    optimize(args, physics_out / "graphshell_physics_bg.wasm")
    glue = physics_out / "graphshell_physics.js"
    compact = physics_out / "graphshell_physics.min.js"
    subprocess.run([args.terser, str(glue), "--module", "--compress", "--mangle",
                    "--output", str(compact)], check=True)
    compact.replace(glue)
    worker = physics_out / "worker.js"
    worker.write_bytes((web / "physics/worker.js").read_bytes())
    assets["physics:wasm"] = physics_out / "graphshell_physics_bg.wasm"
    assets["glue:physics"] = glue
    assets["glue:physics-worker"] = worker


def measure_assets(assets):
    rows = {}
    for name, path in assets.items():
        data = path.read_bytes()
        row = {"raw_bytes": len(data), "sha256": hashlib.sha256(data).hexdigest(),
               "cap_bytes": CAPS[name.split(":")[0]]}
        for level in (6, 9):
            row[f"gzip{level}_bytes"] = len(gzip.compress(data, compresslevel=level, mtime=0))
        row["cap_pass"] = max(row["gzip6_bytes"], row["gzip9_bytes"]) <= row["cap_bytes"]
        rows[name] = row
    return rows


def require_budget(rows):
    failures = [f"{name}: gzip6={r['gzip6_bytes']}, gzip9={r['gzip9_bytes']}, cap={r['cap_bytes']}"
                for name, r in rows.items() if not r["cap_pass"]]
    if failures:
        raise RuntimeError("Viewer delivery budget exceeded: " + "; ".join(failures))


def main():
    parser = argparse.ArgumentParser(description=CLI_DESCRIPTION)
    parser.add_argument("--out-dir", required=True, type=Path)
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--wasm-bindgen", default="wasm-bindgen")
    parser.add_argument("--terser", default="terser", help="Terser CLI; install pinned scripts/package-lock.json dependencies")
    parser.add_argument("--wasm-opt", help="Binaryen wasm-opt CLI (pinned in scripts/package-lock.json); "
                             "runs its size pass over each bound module")
    parser.add_argument("--target-dir", type=Path)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--with-webgpu", action="store_true",
                        help="opt in: also build the WebGPU comparison artifact (`webgpu/`); "
                             "the viewer ships only `webgl2/`")
    parser.add_argument("--with-engine", action="store_true",
                        help="opt in: link the force engine into the route artifacts (inline physics possible); "
                             "the default viewer is engine-free, its physics only in the Worker module")
    args = parser.parse_args()
    web = Path(__file__).resolve().parents[1]
    repo = web.parents[2]
    target = (args.target_dir or web / "target").resolve()
    out = args.out_dir.resolve()
    out.mkdir(parents=True, exist_ok=True)
    commands = {}
    minifiers = {}
    assets = {}
    artifacts = {**ARTIFACTS, **(WEBGPU_COMPARISON if args.with_webgpu else {})}
    for artifact, features in artifacts.items():
        features = features + (ENGINE if args.with_engine else [])
        command = [args.cargo, "build", "--profile", "viewer",
                   "--target", "wasm32-unknown-unknown", "--no-default-features",
                   "--features", ",".join(features),
                   "--target-dir", str(target), "-j1"]
        if args.offline:
            command.append("--offline")
        env, extra = viewer_rustflags()
        command += extra
        subprocess.run(command, cwd=web, env=env, check=True)
        commands[artifact] = command
        raw = target / "wasm32-unknown-unknown/viewer/graphshell_web.wasm"
        artifact_out = out / artifact
        artifact_out.mkdir(parents=True, exist_ok=True)
        subprocess.run([args.wasm_bindgen, "--target", "web", "--remove-name-section",
                        "--out-name", "graphshell_web", "--out-dir", str(artifact_out), str(raw)],
                       check=True)
        optimize(args, artifact_out / "graphshell_web_bg.wasm")
        glue = artifact_out / "graphshell_web.js"
        glue_input_sha256 = hashlib.sha256(glue.read_bytes()).hexdigest()
        compact = artifact_out / "graphshell_web.min.js"
        minify_command = [args.terser, str(glue), "--module", "--compress", "--mangle",
                          "--output", str(compact)]
        subprocess.run(minify_command, check=True)
        compact.replace(glue)
        minifiers[artifact] = {"command": minify_command, "input_sha256": glue_input_sha256}
        assets[f"wasm:{artifact}"] = artifact_out / "graphshell_web_bg.wasm"
        assets[f"glue:{artifact}"] = glue
    build_physics_worker(args, web, target, out, assets, commands)
    assets["mount"] = web / "viewer.js"
    assets["history"] = web / "fixtures/site-repository-host-history.json"
    rows = measure_assets(assets)
    report = {"source": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo,
                                                text=True).strip(),
              "profile": "viewer", "artifacts": artifacts,
              "engine_free": not args.with_engine,
              "commands": commands, "rustc": subprocess.check_output(
                  [os.environ.get("RUSTC", "rustc"), "--version"], text=True).strip(),
              "manifest_sha256": hashlib.sha256((web / "Cargo.toml").read_bytes()).hexdigest(),
              "minifiers": minifiers,
              "minifier_version": subprocess.check_output([args.terser, "--version"], text=True).strip(),
              "wasm_opt": ({"command": WASM_OPT_FLAGS, "version": subprocess.check_output(
                  [args.wasm_opt, "--version"], text=True).strip()} if args.wasm_opt else None),
              "viewer_cfg": VIEWER_CFG,
              "sizes": rows, "all_caps_pass": all(r["cap_pass"] for r in rows.values())}
    (out / "viewer-delivery.json").write_text(json.dumps(report, indent=2) + "\n")
    require_budget(rows)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
