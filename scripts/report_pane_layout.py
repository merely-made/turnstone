"""Report what each step of scenarios/pane_layout.scn spent on style, layout and painting.

usage: report_pane_layout.py SCENARIO LOG [LOG ...] [--least] [--json]

Each LOG is the app's standard output from a run with
RUST_LOG=turnstone::layout=debug,turnstone::selfdrive=debug,turnstone::shell::render=debug
With several logs, every number is the middle one of the runs. --least takes each
step from the fastest run among those with the usual number of layouts, which is
closest to a quiet machine.
"""

import json
import re
import statistics
import sys

COLOUR = re.compile(r"\x1b\[[0-9;]*m")
FIELD = re.compile(r"(\w+)=(?:\"([^\"]*)\"|(\S+))")
FRAME = "native inline prep"
WHOLE = "native prep profile"
MARK = "begin app step"
A11Y = "native a11y primary"


def labels(scenario):
    found = []
    held = None
    for raw in scenario.splitlines():
        line = raw.strip()
        if line.startswith("# == "):
            held = [part.strip() for part in line[5:].split("|")]
        elif line == "assert visible" and held:
            pane, step, times = (held + ["", "1"])[:3] if len(held) < 3 else held[:3]
            found.append((pane, step, int(times or 1)))
            held = None
    return found


def fields(line):
    return {name: quoted or plain for name, quoted, plain in FIELD.findall(line)}


def number(values, name):
    try:
        return float(values.get(name, 0))
    except ValueError:
        return 0.0


def groups(log):
    current = None
    for raw in log.splitlines():
        line = COLOUR.sub("", raw)
        if MARK in line and fields(line).get("verb") == "assert":
            if current is not None:
                yield current
            current = {"layouts": [], "paints": [], "frames": 0, "a11y": [], "whole": []}
        elif current is None:
            continue
        elif "interface laid out" in line:
            values = fields(line)
            current["layouts"].append(
                (number(values, "style_ms"), number(values, "layout_ms"), int(number(values, "nodes")))
            )
        elif "interface painted" in line:
            values = fields(line)
            current["paints"].append((number(values, "paint_ms"), int(number(values, "commands"))))
        elif FRAME in line:
            current["frames"] += 1
        elif WHOLE in line:
            values = fields(line)
            current["whole"].append(sum(number(values, name) for name in values if name.endswith("_ms")))
        elif A11Y in line:
            current["a11y"].append(number(fields(line), "a11y_primary_ms"))
    if current is not None:
        yield current


def report(scenario, log):
    rows = []
    for (pane, step, times), group in zip(labels(scenario), groups(log)):
        style = [one[0] for one in group["layouts"]]
        layout = [one[1] for one in group["layouts"]]
        both = [a + b for a, b in zip(style, layout)]
        paint = [one[0] for one in group["paints"]]
        middle = lambda values: statistics.median(values) if values else 0.0
        rows.append(
            {
                "pane": pane,
                "step": step,
                "times": times,
                "frames": group["frames"],
                "layouts": len(both),
                "nodes": max((one[2] for one in group["layouts"]), default=0),
                "style_ms": middle(style),
                "layout_ms": middle(layout),
                "worst_ms": max(both, default=0.0),
                "paint_ms": middle(paint),
                "a11y_ms": middle(group["a11y"]),
                "frame_ms": middle(group["whole"]),
                "worst_frame_ms": max(group["whole"], default=0.0),
                "each_ms": (sum(both) + sum(paint)) / times,
                "layout_each_ms": sum(both) / times,
            }
        )
    return rows


def together(runs, least):
    rows = []
    for same in zip(*runs):
        if least:
            usual = max(statistics.multimode(one["layouts"] for one in same))
            alike = [one for one in same if one["layouts"] == usual]
            rows.append(min(alike, key=lambda one: (one["layout_each_ms"], one["paint_ms"])))
            continue
        row = dict(same[0])
        for name in ("frames", "layouts", "nodes"):
            row[name] = statistics.median_high(one[name] for one in same)
        for name in row:
            if name.endswith("_ms"):
                row[name] = statistics.median(one[name] for one in same)
        rows.append(row)
    return rows


def main():
    arguments = [one for one in sys.argv[1:] if not one.startswith("--")]
    scenario, *logs = (open(path, encoding="utf-8", errors="replace").read() for path in arguments)
    rows = together([report(scenario, log) for log in logs], "--least" in sys.argv)
    if "--json" in sys.argv:
        print(json.dumps(rows, indent=1))
        return
    print("| Pane | Step | Times | Frames | Layouts | Nodes | Style | Layout | Worst | Paint | Accessibility | Whole frame | Slowest frame | Style and layout per step |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for row in rows:
        print(
            "| {pane} | {step} | {times} | {frames} | {layouts} | {nodes} | {style_ms:.2f} | {layout_ms:.2f} "
            "| {worst_ms:.2f} | {paint_ms:.2f} | {a11y_ms:.2f} | {frame_ms:.1f} | {worst_frame_ms:.1f} "
            "| {layout_each_ms:.1f} |".format(**row)
        )


if __name__ == "__main__":
    main()
