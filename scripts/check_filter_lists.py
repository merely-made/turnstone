#!/usr/bin/env python3
import argparse
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
WIDTH, HEIGHT = 220, 60


def picture(*colour):
    def part(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    rows = (b"\0" + bytes(colour) * WIDTH) * HEIGHT
    size = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    parts = part(b"IHDR", size) + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")
    return b"\x89PNG\r\n\x1a\n" + parts


NEWS = """<!doctype html><html lang=en><title>Local news</title>
<link rel=stylesheet href=/own/style.css><link rel=stylesheet href=/ads/track.css>
<h1>Local news</h1><p>A page with a picture of its own and one from an advertiser.</p>
<p><img src=/own/picture.png width=220 height=60 alt="Its own picture"></p>
<p><img src=/ads/banner.png width=220 height=60 alt="An advertisement"></p>"""
TRAP = "<!doctype html><html lang=en><title>The trap</title><h1>The trap</h1><p>This page is on the list.</p>"
FILES = {
    "/news.html": ("text/html; charset=utf-8", NEWS),
    "/trap.html": ("text/html; charset=utf-8", TRAP),
    "/own/style.css": ("text/css", "h1 { color: rgb(40, 110, 60) }"),
    "/own/picture.png": ("image/png", picture(46, 139, 87)),
    "/ads/track.css": ("text/css", "p { border-left: 6px solid crimson }"),
    "/ads/banner.png": ("image/png", picture(220, 20, 60)),
    "/ads.txt": ("text/plain", "! Title: Made up ads\n! Expires: 4 days\n/ads/*\n"),
    "/dangers.txt": ("text/plain", "! Title: Made up dangers\n/trap.html$document\n"),
}


class Site(BaseHTTPRequestHandler):
    asked = []

    def do_GET(self):
        known = FILES.get(self.path)
        if known:
            Site.asked.append(self.path)
        kind, body = known or ("text/plain", "")
        body = body if isinstance(body, bytes) else body.encode()
        self.send_response(200 if known else 404)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def loads(asked, page):
    parts = []
    for path in asked:
        if path == page:
            parts.append([])
        elif parts:
            parts[-1].append(path)
    return parts


def main():
    parser = argparse.ArgumentParser(description="Runs Turnstone with made up filter lists and checks what a site was asked for.")
    parser.add_argument("captures", type=Path)
    parser.add_argument("app", nargs="+")
    parser.add_argument("--limit", type=int, default=300)
    args = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}"
    captures = args.captures.resolve()
    captures.mkdir(parents=True, exist_ok=True)
    failures = []

    def check(what, held):
        print("ok  " if held else "FAIL", what)
        if not held:
            failures.append(what)

    with tempfile.TemporaryDirectory() as root:
        env = dict(
            os.environ,
            LIST_SITE=address,
            OTHER_SITE=address.replace("127.0.0.1", "localhost"),
            TURNSTONE_ROOT=root,
            TURNSTONE_SCENARIO=str(HERE.parent / "scenarios" / "filter_lists.scn"),
            TURNSTONE_CAPTURE_DIR=str(captures),
        )
        subprocess.run(args.app, env=env, timeout=args.limit, check=False)
    server.shutdown()
    asked = Site.asked
    (captures / "requests.json").write_text(json.dumps(asked, indent=1))
    check("the run ends well", (captures / "scenario.done").read_text().startswith("RESULT ok"))
    ads = [any(path.startswith("/ads/") for path in part) for part in loads(asked, "/news.html")]
    own = [any(path.startswith("/own/") for path in part) for part in loads(asked, "/news.html")]
    check("without lists the advertiser is asked", ads[:1] == [True])
    check("with the list it is not", ads[1:2] == [False])
    check("a site without the lists asks it again", ads[2:3] == [True])
    check("and not once they are back on", len(ads) > 3 and not any(ads[3:]))
    check("the page's own files always arrive", len(own) > 3 and all(own))
    check("each list is asked for once", [asked.count(name) for name in ("/ads.txt", "/dangers.txt")] == [1, 1])
    check("a dangerous page is asked for only after the warning", asked.count("/trap.html") == 1)
    print("pictures and requests:", captures)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
