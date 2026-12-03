"""Run Turnstone's local source and dependency checks from any directory."""
from pathlib import Path
import subprocess
import sys


SCRIPTS = Path(__file__).resolve().parent
LINUX = "x86_64-unknown-linux-gnu"
WINDOWS = "x86_64-pc-windows-msvc"


def main():
    checks = [
        ["check_source_size.py"],
        ["-m", "unittest", "discover", "-p", "test_check_*.py"],
    ]
    for target, features in (
        (LINUX, ""), (WINDOWS, ""), (LINUX, "audio"), (LINUX, "authoring"),
        (LINUX, "full-services"), (LINUX, "servo,nomadnet,wasm,piccolo"), (WINDOWS, "weld,scry"),
    ):
        args = ["check_default_links.py", "--target", target]
        if features:
            args.extend(["--features", features])
        if features == "weld,scry":
            args.extend(["--expect", "welding", "--expect", "scrying-engine"])
        checks.append(args)
    failed = False
    for args in checks:
        print("python", *args, flush=True)
        result = subprocess.run([sys.executable, *args], cwd=SCRIPTS)
        failed |= result.returncode != 0
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
