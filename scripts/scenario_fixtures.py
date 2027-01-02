"""Local inputs shared by the native Turnstone scenarios. See scenarios/fixtures/README.md."""

import json
import shutil
import subprocess
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Event, Thread


REPO = Path(__file__).resolve().parents[1]
FIXTURES = REPO / "scenarios/fixtures"


class LocalPages(SimpleHTTPRequestHandler):
    extensions_map = {**SimpleHTTPRequestHandler.extensions_map, ".jsonld": "application/ld+json"}

    def list_directory(self, path):
        self.send_error(404)

    def log_message(self, *_):
        pass


@contextmanager
def pages(name):
    directory, variable = {
        "browsing_trail": ("browsing_trail", "TRAIL_FIXTURE_BASE"),
        "linked_records": ("linked_records", "TURNSTONE_RECORD_EXPORT_URL"),
        "page_reading": ("page_reading", "PAGE_FIXTURES"),
        "page_flip": ("page_flip", "FLIP_FIXTURES"),
    }[name]
    path = FIXTURES / directory
    handler = partial(LocalPages, directory=str(path))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        origin = f"http://127.0.0.1:{server.server_port}"
        env = {variable: origin, "TURNSTONE_OFFLINE": "0"}
        if name == "linked_records":
            env[variable] += "/strength.jsonld"
            env["TURNSTONE_ONTOLOGY_DIR"] = str(path)
        worker = Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield env
        finally:
            server.shutdown()
            worker.join()


def trail_members(session, origin):
    graph = json.loads((session / "graph.json").read_bytes())
    (source,) = [node["node_id"] for node in graph["nodes"] if node["url"] == origin + "/a.html"]
    first, second = [node["node_id"] for node in graph["nodes"] if node["url"] == origin + "/b.html"]
    if len({source, first, second}) != 3:
        raise ValueError("expected three different browsing surfaces")
    return dict(TRAIL_SOURCE_SURFACE=source, TRAIL_FIRST_SURFACE=first, TRAIL_SECOND_SURFACE=second)


def second_viewer(fixtures):
    folder = fixtures / "second-viewer"
    shutil.copytree(fixtures / "viewer-nodes", folder)
    manifest = folder / "mod.toml"
    text = manifest.read_text(encoding="utf8")
    text = text.replace('"nodes-viewer"', '"second-viewer"').replace('"Nodes viewer"', '"Second viewer"')
    manifest.write_text(text, encoding="utf8")
    return {"TURNSTONE_MOD_SECOND": str(folder)}


@contextmanager
def smolweb_pack(exe, env, scratch, *, live_install):
    """Call the real pack installer in an isolated profile, synchronizing on actual captures."""
    profile = Path(env["TURNSTONE_ROOT"]).resolve()
    if not profile.is_relative_to(scratch.resolve()) or (profile / "engine-packs").exists():
        raise ValueError("expected a new disposable profile under the run directory")
    bundle = scratch / "bundle"
    bundle.mkdir()
    tool = exe.with_name("turnstone-smolweb-pack" + exe.suffix)
    shutil.copy2(tool, bundle)
    shutil.copy2(REPO / "ports/smolweb-pack/pack.json", bundle)

    def command(*args):
        subprocess.run([exe, "engine-pack", *args], env=env, check=True, timeout=20)

    if not live_install:
        command("install", bundle)
        yield
        return

    captures = Path(env["TURNSTONE_CAPTURE_DIR"])
    if not captures.resolve().is_relative_to(scratch.resolve()):
        raise ValueError("expected fresh local captures")
    installed = scratch / "installed"
    removed = scratch / "removed"
    env.update(PACK_INSTALLED=str(installed), PACK_REMOVED=str(removed))
    stop = Event()
    errors = []

    def drive():
        try:
            for image, action, arg, done in [
                ("01_before_install", "install", bundle, installed),
                ("02_pack_live", "remove", "smolweb", removed),
            ]:
                while not (captures / (image + ".png")).exists():
                    if stop.wait(0.1):
                        return
                command(action, arg)
                done.write_text(action, encoding="ascii")
        except Exception as error:
            errors.append(error)

    worker = Thread(target=drive, daemon=True)
    worker.start()
    try:
        yield
    finally:
        stop.set()
        worker.join()
    if errors:
        raise errors[0]
    if not removed.is_file():
        raise RuntimeError("the pack install/remove sequence did not complete")
