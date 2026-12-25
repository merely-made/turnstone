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
MOVES = """<!doctype html><html lang=en><title>A page that moves on</title>
<h1>A page that moves on</h1><p>It goes to the trap once.</p>
<script>
if (!document.cookie.includes("moved")) {
  setTimeout(() => {
    document.cookie = "moved=1; path=/; max-age=600";
    location = "/trap.html";
  }, 1500);
}
</script>"""
TRAP = "<!doctype html><html lang=en><title>The trap</title><h1>The trap</h1><p>This page is on the list.</p>"
FILES = {
    "/news.html": ("text/html; charset=utf-8", NEWS),
    "/moves.html": ("text/html; charset=utf-8", MOVES),
    "/trap.html": ("text/html; charset=utf-8", TRAP),
    "/own/style.css": ("text/css", "h1 { color: rgb(40, 110, 60) }"),
    "/own/picture.png": ("image/png", picture(46, 139, 87)),
    "/ads/track.css": ("text/css", "p { border-left: 6px solid crimson }"),
    "/ads/banner.png": ("image/png", picture(220, 20, 60)),
    "/ads.txt": ("text/plain", "! Title: Made up ads\n! Expires: 4 days\n/ads/*\n"),
    "/dangers.txt": ("text/plain", "! Title: Made up dangers\n/trap.html$document\n"),
}
DETOUR = "/detour"
VIEWERS = {
    "scry": ("System webview", "scrying.web"),
    "servo": ("Servo", "graft.servo"),
    "weld": ("Chromium", "weld.chromium"),
}


class Site(BaseHTTPRequestHandler):
    asked = []

    def do_GET(self):
        known = FILES.get(self.path)
        if known:
            Site.asked.append(self.path)
        kind, body = known or ("text/plain", "")
        body = body if isinstance(body, bytes) else body.encode()
        if self.path == DETOUR:
            self.send_response(302)
            self.send_header("Location", "/trap.html")
        else:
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
    parser.add_argument("--viewer", choices=VIEWERS, help="the web view to show the pages in, instead of Turnstone's own engine")
    args = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}"
    captures = args.captures.resolve()
    captures.mkdir(parents=True, exist_ok=True)
    label, engine = VIEWERS.get(args.viewer, ("", ""))
    scenario = "filter_lists_hosted.scn" if args.viewer else "filter_lists.scn"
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
            HOSTED_LABEL=label,
            HOSTED_ENGINE=engine,
            TURNSTONE_ROOT=root,
            TURNSTONE_SCENARIO=str(HERE.parent / "scenarios" / scenario),
            TURNSTONE_CAPTURE_DIR=str(captures),
        )
        subprocess.run(args.app, env=env, timeout=args.limit, check=False)
    server.shutdown()
    asked = Site.asked
    (captures / "requests.json").write_text(json.dumps(asked, indent=1))
    check("the run ends well", (captures / "scenario.done").read_text().startswith("RESULT ok"))
    ads = [any(path.startswith("/ads/") for path in part) for part in loads(asked, "/news.html")]
    own = [any(path.startswith("/own/") for path in part) for part in loads(asked, "/news.html")]
    if args.viewer:
        check("Turnstone's own engine loads the page first", ads[:1] == [True])
        ads, own = ads[1:], own[1:]
        moves = asked.count("/moves.html")
        check("the web view asks for a page once each time it opens", moves == 5)
    check("without lists the advertiser is asked", ads[:1] == [True])
    check("with the list it is not", ads[1:2] == [False])
    check("a site without the lists asks it again", ads[2:3] == [True])
    check("and not once they are back on", len(ads) > 3 and not any(ads[3:]))
    check("the page's own files always arrive", len(own) > 3 and all(own))
    check("each list is asked for once", [asked.count(name) for name in ("/ads.txt", "/dangers.txt")] == [1, 1])
    visits = asked.count("/trap.html")
    if args.viewer == "servo":
        check("a dangerous page is asked for after the warning, and by each redirect", visits == 3)
    else:
        check("a dangerous page is asked for only after the warning", visits == 1)
    print("pictures and requests:", captures)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
