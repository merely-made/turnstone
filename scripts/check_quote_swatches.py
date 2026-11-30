#!/usr/bin/env python3
"""Exercise quote wires, source tiles and reverse jumps after an offline restart.

Run on a desktop with an authoring-enabled Turnstone and Graphshell's Unix
private_workshop_fixture. Pass their executable paths and a new receipt directory.
"""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
from threading import Thread


QUOTE = "Keep the earlier title in the index."
CORRECTION = "The second proof corrected the page numbers."
PROOF = "Proof copy"
EDITOR = "Editorial history"
PAGES = {
    "proof": (PROOF, f"The café proof arrived on Tuesday. {QUOTE} {CORRECTION}"),
    "editor": (EDITOR, f"An editor’s note quotes the proof. {QUOTE} The note survives."),
}
REPO = Path(__file__).resolve().parents[1]
PRIMARY_CLIPS = [(PROOF, QUOTE), (PROOF, CORRECTION), (EDITOR, QUOTE), (PROOF, QUOTE)]
READER_USES = {
    "proof": (0, [("primary", 1), ("primary", 4), ("second", 1)]),
    "editorial": (2, [("primary", 3)]),
}
CLOSE_NOTE = "act Toggle live content\nsettle 12\n"


def clip(title, literal, receipt, ordinal, configure_search=False):
    context = """choose-suggestion Search settings
choose-suggestion Characters around each match
insert 0
choose-suggestion Enter a value
key escape
act Search saved sources
choose-suggestion Search options
""" if configure_search else ""
    return f"""act Search saved sources
choose-suggestion Search options
{context}choose-suggestion Search mode
choose-suggestion Phrase
insert {literal}
settle 8
wait-research-search 240
choose-suggestion {title}
wait-saved-reader 600
assert snap saved-reader-quote == {literal}
record-saved-sources selected_{receipt}
act Open Inspector pane
settle 8
scroll 855 445 100000
settle 5
click surface:inspector role:button Research tools
settle 5
scroll 855 445 100000
settle 5
click surface:inspector role:button Clip saved passage
settle 60
act Open research note
settle 30
assert text quotes {ordinal}
"""


def seed(origin):
    steps = "act New session\nsettle 8\nact New research note\nsettle 30\n"
    for index, slug in enumerate(PAGES, 1):
        steps += f"""open {origin}/{slug}.html
settle 45
act Save source and keep
settle 25
record-source-captures keep_{index}
wait-source-capture 600 {index} saved
"""
    # First make a second note with one use of the same exact Proof passage.
    steps += "act Open Inspector pane\nsettle 8\nact Open research note\nsettle 30\n"
    steps += clip(PROOF, QUOTE, 5, 1, configure_search=True)
    steps += CLOSE_NOTE
    # The active note retains the original four-wire and two-tile fixture.
    steps += "act New research note\nsettle 30\n"
    for index, (title, literal) in enumerate(PRIMARY_CLIPS, 1):
        steps += clip(title, literal, index, index)
    return steps + CLOSE_NOTE + "act id:session:save\nsettle 20\n"


def note_quote_ranges(note):
    # Independently read the saved note. Each fixture clip has its own line;
    # the same words also appear inside provenance JSON, which is not a use.
    uses = []
    offset = 0
    for line in note.read_bytes().splitlines(keepends=True):
        words = line.rstrip(b"\r\n")
        if words in (QUOTE.encode(), CORRECTION.encode()):
            uses.append((words.decode(), offset, offset + len(words)))
        offset += len(line)
    return uses


def note_fixtures(directory):
    shapes = {
        tuple(literal for _, literal in PRIMARY_CLIPS): "primary",
        (QUOTE,): "second",
    }
    notes = {}
    for path in directory.glob("*.djot"):
        uses = note_quote_ranges(path)
        name = shapes.get(tuple(words for words, _, _ in uses))
        if name is None or name in notes:
            raise RuntimeError(f"{path.name}: unexpected quote bodies")
        notes[name] = (path, [(start, end) for _, start, end in uses])
    if notes.keys() != {"primary", "second"}:
        raise RuntimeError("Expected two distinct saved notes with the fixture's quote bodies")
    return notes


def inspect(selected, notes):
    primary, note_ranges = notes["primary"]
    note = f"""act Open research note
settle 25
assert snap saved-reader-state == None
assert snap knot-note-address == {primary.resolve().as_uri()}
scroll 800 445 -100000
settle 5
"""

    def select_group(index):
        other = 2 if index == 1 else 1
        return (f"click surface:knot key:quote-share-{other}\nsettle 3\n"
                f"click surface:knot key:quote-share-{index}\nsettle 3\n")

    steps = ("assert snap network-offline == true\nact Open Inspector pane\n"
             "settle 3\nact Close pane\nsettle 8\n")
    # Look up and follow backlinks before explicitly opening a research note
    # or using any in-note swatch. The last backlink lands in the second note.
    steps += reader_jumps(selected, notes) + note + select_group(1)
    steps += f"""assert text 2 of 3 passages
assert text 1 of 3 passages
assert text {QUOTE}
assert text {CORRECTION}
click surface:knot key:quote-reverse-1
settle 3
capture reverse
"""
    for ordinal in (1, 4):
        start, end = note_ranges[ordinal - 1]
        steps += f"""click surface:knot key:quote-backlink-{ordinal}
settle 5
assert snap knot-visible-selection == {start}..{end}
capture use_{ordinal}
scroll 800 445 -100000
settle 5
"""
    for key, slug, literal, name, index in [
        ("quote-wire-4 @aria-pressed=true", "proof", QUOTE, "wire", 3),
        ("quote-passage-1", "proof", QUOTE, "member", 0),
        ("quote-passage-2", "proof", CORRECTION, "other_member", 1),
        ("quote-passage-3", "editor", QUOTE, "other_capture", 2),
    ]:
        target = selected[index]["target"]
        selector = target["selector"]
        if key.startswith("quote-passage"):
            steps += select_group(2 if slug == "editor" else 1)
            if index in (1, 2):
                start, end = note_ranges[index]
                steps += f"""click surface:knot key:quote-reverse-{index + 1}
settle 5
assert snap knot-visible-selection == {start}..{end}
scroll 800 445 -100000
settle 5
"""
        steps += f"""click surface:knot key:{key}
settle 12
wait-saved-reader 600
assert snap saved-reader-quote == {literal}
assert snap saved-reader-origin ~ /{slug}.html
assert snap saved-reader-manifest == {target["key"]["annotation_manifest"]}
assert snap saved-reader-selector == {selector["start"]}..{selector["end"]}
record-saved-sources {name}
"""
        if name == "wire":
            steps += "capture quoted_passage\n"
        steps += note
    return steps


def reader_jumps(selected, notes):
    steps = ""
    cases = [(source, reader_index, len(uses), note, ordinal)
             for source, (reader_index, uses) in READER_USES.items()
             for note, ordinal in uses]
    # Jump to the other note last, immediately before checking the destination
    # of Open research note.
    cases.sort(key=lambda case: case[3] == "second")
    for index, (source, reader_index, expected_count, note, ordinal) in enumerate(cases):
        reader = selected[reader_index]
        quote = PRIMARY_CLIPS[reader_index][1]
        path, ranges = notes[note]
        start, end = ranges[ordinal - 1]
        label = f"{path.name} · Quote {ordinal}"
        steps += f"""open {reader["url"]}
wait-saved-reader 600
assert snap saved-reader-quote == {quote}
assert node role:link What else quotes this passage?
click surface:content role:link What else quotes this passage?
settle 40
assert snap saved-reader-citation-count == {expected_count}
"""
        if index == 0:
            steps += "assert snap knot-live-note-count == 0\n"
            for result_note, result_ordinal in READER_USES["proof"][1]:
                steps += f"assert node role:link {notes[result_note][0].name} · Quote {result_ordinal}\n"
            steps += "capture reader_proof_matches\nsettle 5\n"
        steps += f"""assert node role:link {label}
click surface:content role:link {label}
settle 30
assert snap saved-reader-state == None
assert snap knot-note-address == {path.resolve().as_uri()}
assert snap knot-visible-selection == {start}..{end}
capture reader_use_{source}_{note}_{ordinal}
"""
    return steps


def run_app(binary, profile, endpoint, output, steps, offline):
    output.mkdir()
    scenario = output / "run.scn"
    scenario.write_text("resize 1024 600\nsettle 20\nkey escape\n" + steps, encoding="utf-8")
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("TURNSTONE_", "GRAPHSHELL_", "MERE_", "PERSONAE_"))}
    for key in ("XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "MERE_ROOT"):
        env[key] = str(profile / key)
    env.update(TURNSTONE_ROOT=str(profile / "app"), GRAPHSHELL_APP_ENDPOINT=endpoint,
               TURNSTONE_CAPTURE_DIR=str(output), TURNSTONE_SCENARIO=str(scenario),
               TURNSTONE_OFFLINE=str(int(offline)), TURNSTONE_A11Y_PUBLIC_FIXTURE_RECEIPT="1",
               RUST_LOG="warn")
    with (output / "app.log").open("w") as log:
        subprocess.run([binary], cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT,
                       check=True, timeout=480)
    result = (output / "scenario.done").read_text()
    if not result.startswith("RESULT ok"):
        raise RuntimeError(result)


def read_reader(directory, name, origin, slug, literal):
    snapshot = json.loads((directory / f"{name}.saved-sources.json").read_text())
    matches = []
    for reader in snapshot["readers"]:
        body, target = reader["content"], reader["target"]
        if reader["phase"] != "Ready" or not body or body["origin"] != f"{origin}/{slug}.html":
            continue
        sel = target["selector"]
        if sel and body["text"][sel["start"]:sel["end"]] == literal:
            saved = {"target": target, "url": reader["url"]}
            if saved not in matches:
                matches.append(saved)
    if len(matches) != 1:
        raise RuntimeError(f"{name}: expected one exact saved reader, found {len(matches)}")
    return matches[0]


def read_target(directory, name, origin, slug, literal):
    return read_reader(directory, name, origin, slug, literal)["target"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "broker", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    with args.binary.open("rb") as binary:
        binary_hash = hashlib.file_digest(binary, "sha256").hexdigest()
    with tempfile.TemporaryDirectory(prefix="ts-quotes-") as tmp:
        profile = Path(tmp)
        site = profile / "site"
        site.mkdir()
        for slug, (title, body) in PAGES.items():
            (site / f"{slug}.html").write_text(
                f"<!doctype html><meta charset=utf-8><title>{title}</title><p>{body}</p>",
                encoding="utf-8")
        with (output / "broker.log").open("w") as log, subprocess.Popen(
            [args.broker.resolve(), profile / "custody"], text=True, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=log
        ) as broker:
            try:
                ready = json.loads(broker.stdout.readline())
                if not (ready["ready"] and ready["synthetic"] and ready["pid"] == broker.pid):
                    raise RuntimeError("Expected the synthetic custody broker")
                handler = partial(SimpleHTTPRequestHandler, directory=site)
                with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
                    host, port = server.server_address
                    origin = f"http://{host}:{port}"
                    thread = Thread(target=server.serve_forever, daemon=True)
                    thread.start()
                    try:
                        run_app(args.binary.resolve(), profile, ready["endpoint"],
                                output / "seed", seed(origin), False)
                    finally:
                        server.shutdown()
                        thread.join()
                try:
                    socket.create_connection((host, port), timeout=2).close()
                except ConnectionRefusedError:
                    pass
                else:
                    raise RuntimeError("The origin is still accepting connections")
                cold = output / "offline"
                readers = [read_reader(output / "seed", f"selected_{n}", origin, slug, literal)
                            for n, (slug, literal) in enumerate(
                                [("proof", QUOTE), ("proof", CORRECTION), ("editor", QUOTE),
                                 ("proof", QUOTE), ("proof", QUOTE)], 1)]
                selected = [reader["target"] for reader in readers]
                if not (selected[0] == selected[3] == selected[4]):
                    raise RuntimeError("The three clips selected different saved passages")
                notes = note_fixtures(profile / "app" / "notes")
                run_app(args.binary.resolve(), profile, ready["endpoint"], cold,
                        inspect(readers, notes), True)
                wire = read_target(cold, "wire", origin, "proof", QUOTE)
                member = read_target(cold, "member", origin, "proof", QUOTE)
                other = read_target(cold, "other_member", origin, "proof", CORRECTION)
                editor = read_target(cold, "other_capture", origin, "editor", QUOTE)
                if not (selected[:4] == [wire, other, editor, member]
                        and wire == member and wire != other and wire["key"] == other["key"]
                        and wire["key"] != editor["key"]):
                    raise RuntimeError("Wire and membership do not identify the expected targets")
                with args.binary.open("rb") as binary:
                    if hashlib.file_digest(binary, "sha256").hexdigest() != binary_hash:
                        raise RuntimeError("Turnstone changed during the replay")
                (output / "result.json").write_text(json.dumps({
                    "turnstone_sha256": binary_hash,
                    "origin_refused_before_restart": True,
                    "unique_passages": len({json.dumps(t, sort_keys=True) for t in selected}),
                    "quote_occurrences": len(selected),
                    "quotes_of_first_passage": [n for n, t in enumerate(selected, 1) if t == wire],
                    "verified_note_byte_ranges": {
                        path.name: dict(enumerate(ranges, 1)) for path, ranges in notes.values()
                    },
                    "verified_reader_quote_uses": {
                        source: [[notes[note][0].name, ordinal] for note, ordinal in uses]
                        for source, (_, uses) in READER_USES.items()
                    },
                    "wire_and_member": wire,
                    "second_proof_passage": other, "editorial_copy": editor,
                }, indent=2) + "\n")
            finally:
                if broker.poll() is None:
                    broker.communicate("quit\n", timeout=30)


if __name__ == "__main__":
    main()
