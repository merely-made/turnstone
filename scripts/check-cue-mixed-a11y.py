#!/usr/bin/env python3
"""Check Servo's published semantics in cue_ui_mixed.scn, not VoiceOver output.

Use record-idle files from the public loopback fixture with accessibility
active and TURNSTONE_A11Y_PUBLIC_FIXTURE_RECEIPT=1. No extra snapshot needed.
"""

import argparse
import json
from pathlib import Path


def check(path):
    report = json.loads(path.read_text(encoding="utf-8"))
    if not report["public_fixture_text"] or report["surface_count"] != 1:
        raise ValueError("expected one active public fixture surface")
    (surface,) = report["surfaces"]
    nodes = [node for tree in surface["trees"] for node in tree["nodes"]]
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
            n for n in nodes
            if n["role"] == role and n["value" if role == "Label" else "label"] == text
        ]
        if len(matches) != 1:
            raise ValueError(f"expected one {role} for {text!r}, got {len(matches)}")
        node = matches[0]
        if role in ("Button", "TextInput") and node["actions"]:
            raise ValueError(f"{role} advertises an action the Servo adapter refuses")
        if role != "Label" and any(
            n["role"] == "Label" and n["value"] == text for n in nodes
        ):
            raise ValueError(f"duplicate navigable text for {role}")
    if any(
        n["role"] == "TextRun" and n["value"] is None and not n["text_redacted"]
        for n in nodes
    ):
        raise ValueError("invalid text range: TextRun without a value")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receiving", type=Path)
    args = parser.parse_args()
    scenario = Path(__file__).resolve().parents[1] / "scenarios/cue_ui_mixed.scn"
    failures = []
    tags = [line.split()[1] for line in scenario.read_text().splitlines()
            if line.startswith("record-idle ")]
    for tag in tags:
        try:
            check(args.receiving / f"{tag}.foreign-a11y.json")
        except (ValueError, KeyError, OSError) as error:
            failures.append(f"{tag}: {error}")
    if not tags or failures:
        raise SystemExit("\n".join(failures) or "missing mixed Servo checkpoints")
    print(f"Servo published accessible text and named controls at {len(tags)} checkpoints.")
