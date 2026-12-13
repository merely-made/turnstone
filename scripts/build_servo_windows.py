#!/usr/bin/env python3
# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0

"""Build Turnstone with Servo and install that build's ANGLE pair on Windows.

Pass additional cargo build options, e.g. --release --features weld,scry.
Cargo reports both paths even on a fresh-cache hit. Its build directory can
be completely separate from the executable directory.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


DLLS = ("libEGL.dll", "libGLESv2.dll")


def outputs(lines):
    angles, binaries = set(), set()
    for line in lines:
        event = json.loads(line)
        reason = event["reason"]
        if reason == "build-script-executed":
            package = event["package_id"].rsplit("#", 1)[-1].split("@", 1)[0]
            if package == "mozangle":
                angles.add(Path(event["out_dir"]))
        elif reason == "compiler-artifact" and event.get("executable"):
            target = event["target"]
            if (target["name"] == "turnstone" and "bin" in target["kind"]
                    and "servo" in event["features"]):
                binaries.add(Path(event["executable"]))
    if len(angles) != 1 or len(binaries) != 1:
        raise ValueError(f"expected one mozangle output and one Servo-enabled "
                         f"Turnstone binary; got {angles} and {binaries}")
    return angles.pop(), binaries.pop()


def stage(source, binary):
    if binary.name.lower() != "turnstone.exe" or not binary.is_file():
        raise ValueError(f"expected a Windows Turnstone binary, got {binary}")
    directory = binary.parent
    # Prepare and check both inputs before changing either sibling. Don't
    # truncate a loaded DLL or leave a mixed pair on a failed replacement.
    with tempfile.TemporaryDirectory(dir=directory) as temp:
        pending = []
        for name in DLLS:
            src, dest = source / name, directory / name
            if not src.is_file() or not src.stat().st_size:
                raise ValueError(f"missing or empty ANGLE output: {src}")
            if dest.is_file() and dest.read_bytes() == src.read_bytes():
                continue
            if dest.exists() and (not dest.is_file() or (directory / "libcef.dll").exists()):
                raise ValueError(f"conflicting bundled file: {dest}; keep CEF in its own directory")
            staged = Path(temp) / name
            shutil.copyfile(src, staged)
            if staged.read_bytes() != src.read_bytes():
                raise OSError(f"ANGLE copy did not match {src}")
            backup = None
            if dest.exists():
                backup = Path(temp) / (name + ".old")
                shutil.copyfile(dest, backup)
            pending.append((staged, dest, backup))

        installed = []
        try:
            for staged, dest, backup in pending:
                os.replace(staged, dest)
                installed.append((dest, backup))
        except OSError:
            for dest, backup in reversed(installed):
                if backup is None:
                    dest.unlink()
                else:
                    os.replace(backup, dest)
            raise


def build(options):
    command = ["cargo", "build", "--bin", "turnstone", "--features", "servo",
               "--message-format=json-render-diagnostics", *options]
    cargo = subprocess.run(command, cwd=Path(__file__).resolve().parents[1],
                           stdout=subprocess.PIPE, check=True)
    source, binary = outputs(cargo.stdout.splitlines())
    stage(source, binary)
    print(f"Staged ANGLE from {source} beside {binary}")


if __name__ == "__main__":
    try:
        build(sys.argv[1:])
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (OSError, ValueError, KeyError) as error:
        sys.exit(f"Turnstone Windows build: {error}")
