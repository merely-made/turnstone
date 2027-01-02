#!/usr/bin/env python3
"""Check Servo's published semantics in cue_ui_mixed.scn, not VoiceOver output.

Use record-idle files from the public loopback fixture with accessibility
active and TURNSTONE_A11Y_PUBLIC_FIXTURE_RECEIPT=1. No extra snapshot needed.
"""

import argparse
import json
import re
import sys
from pathlib import Path

ON_MACOS = sys.platform == "darwin"


def check(path, *, macos=ON_MACOS):
    report = json.loads(path.read_text(encoding="utf-8"))
    if not report["public_fixture_text"] or report["surface_count"] != 1:
        raise ValueError("expected one active public fixture surface")
    (surface,) = report["surfaces"]
    trees = {tree["tree_id"]: tree for tree in surface["trees"]}
    viewport = trees[surface["root_tree_id"]]
    (attachment,) = [n for n in viewport["nodes"] if n["node_id"] == viewport["focus_node_id"]]
    document = trees.get(attachment["graft_tree_id"])
    if not document:
        raise ValueError("viewport focus does not reach the Servo document")
    (area,) = [n for n in document["nodes"] if n["role"] == "RootWebArea"]
    if area["node_id"] != document["root_node_id"] or area["node_id"] != document["focus_node_id"]:
        raise ValueError("expected the document root itself to be the focused web area")
    if area["label"] != "Servo A":
        raise ValueError(f"expected web area named 'Servo A', got {area['label']!r}")
    if macos:
        (root,) = [n for n in viewport["nodes"] if n["node_id"] == viewport["root_node_id"]]
        if root["role"] != "GenericContainer":
            raise ValueError("expected a transparent viewport around the macOS web area")
    nodes = [(tree["tree_id"], n) for tree in trees.values() for n in tree["nodes"]]
    # AccessKit hides raw TextRuns from direct navigation. A string under
    # an unnamed container is not evidence of an accessible control.
    for role, text in (
        ("Heading", "Servo A"),
        ("TextInput", "Actual page A input"),
        ("Button", "Navigate with A input"),
        ("Label", "TOP A: red"),
        ("Label", "Two independent upstream Servo views, one named process profile."),
        ("Label", "BOTTOM A: blue"),
    ):
        matches = [
            (tree, n) for tree, n in nodes
            if n["role"] == role and n["value" if role == "Label" else "label"] == text
        ]
        if len(matches) != 1:
            raise ValueError(f"expected one {role} for {text!r}, got {len(matches)}")
        tree, node = matches[0]
        if role == "Button":
            if tree != document["tree_id"]:
                raise ValueError("button belongs to a different document")
            if node["actions"] != ["Click"]:
                raise ValueError("expected only Click on the Servo button")
            button = (tree, node["node_id"])
        if role == "TextInput" and node["actions"]:
            raise ValueError(f"{role} advertises an action the Servo adapter refuses")
        if role != "Label" and any(
            n["role"] == "Label" and n["value"] == text for _, n in nodes
        ):
            raise ValueError(f"duplicate navigable text for {role}")
    if any(
        n["role"] == "TextRun" and n["value"] is None and not n["text_redacted"]
        for _, n in nodes
    ):
        raise ValueError("invalid text range: TextRun without a value")
    return button


def check_press(path, button):
    log = re.sub(r"\x1b\[[0-9;]*m", "", path.read_text(encoding="utf-8"))
    for event in ("forwarded Servo accessibility click", "dispatching Servo accessibility Click"):
        lines = [line for line in log.splitlines() if event in line]
        if len(lines) != 1:
            raise ValueError(f"expected one {event!r}, got {len(lines)}")
        address = re.search(r"\btree_id=([\da-f-]+)\s+node_id=(\d+)\b", lines[0])
        if not address or (address[1], int(address[2])) != button:
            raise ValueError(f"{event!r} did not target the final button {button}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receiving", type=Path)
    parser.add_argument("--macos", action=argparse.BooleanOptionalAction, default=ON_MACOS,
                        help="check macOS viewport exposure (defaults to the current platform)")
    parser.add_argument("--dispatch-log", type=Path,
                        help="Graft and layout debug log for one press after the final capture")
    args = parser.parse_args()
    scenario = Path(__file__).resolve().parents[1] / "scenarios/cue_ui_mixed.scn"
    failures = []
    tags = [line.split()[1] for line in scenario.read_text().splitlines()
            if line.startswith("record-idle ")]
    for tag in tags:
        try:
            button = check(args.receiving / f"{tag}.foreign-a11y.json", macos=args.macos)
        except (ValueError, KeyError, OSError) as error:
            failures.append(f"{tag}: {error}")
    if not tags or failures:
        raise SystemExit("\n".join(failures) or "missing mixed Servo checkpoints")
    print(f"Servo published accessible text and named controls at {len(tags)} checkpoints.")
    if args.dispatch_log:
        check_press(args.dispatch_log, button)
        print(f"One typed Click reached Servo layout for {button}.")
