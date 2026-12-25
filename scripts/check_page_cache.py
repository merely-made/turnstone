#!/usr/bin/env python3
import argparse
import base64
import gzip
import json
import os
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
PICTURE = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="
)
PAGE = """<!doctype html><html lang=en><title>{title}</title>
<link rel=stylesheet href=style.css><h1>{title}</h1>
<p>{text}</p><p><img src=picture.png width=120 height=80 alt="A square"></p>"""
FILES = {
    "/kept.html": (
        "text/html; charset=utf-8",
        PAGE.format(title="Kept page", text="Fresh for ten minutes. " * 40).encode(),
        "max-age=600",
    ),
    "/private.html": (
        "text/html; charset=utf-8",
        PAGE.format(title="Private page", text="Never kept.").encode(),
        "no-store",
    ),
    "/style.css": ("text/css", b"h1 { color: rgb(40, 110, 60) } img { border: 4px solid }", "max-age=600"),
    "/picture.png": ("image/png", PICTURE, "no-cache"),
}


class Site(BaseHTTPRequestHandler):
    asked = []

    def do_GET(self):
        kind, body, cache = FILES.get(self.path, ("text/plain", b"", "no-store"))
        known = self.path in FILES
        tag = f'"{self.path}"'
        checked = self.headers.get("If-None-Match")
        status = 304 if known and checked == tag else 200 if known else 404
        packed = "gzip" in (self.headers.get("Accept-Encoding") or "")
        if known:
            Site.asked.append(
                {
                    "path": self.path,
                    "status": status,
                    "checked": checked,
                    "cookie": self.headers.get("Cookie"),
                    "referer": self.headers.get("Referer"),
                    "encodings": self.headers.get("Accept-Encoding"),
                }
            )
        self.send_response(status)
        self.send_header("Cache-Control", cache)
        if known:
            self.send_header("ETag", tag)
        if self.path == "/kept.html":
            self.send_header("Set-Cookie", "visited=yes; Max-Age=600; Path=/")
        if status == 200:
            body = gzip.compress(body) if packed else body
            self.send_header("Content-Type", kind)
            if packed:
                self.send_header("Content-Encoding", "gzip")
        else:
            body = b""
        if status != 304:
            self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def run(app, scenario, address, root, captures, limit):
    folder = captures / scenario
    folder.mkdir(parents=True, exist_ok=True)
    Site.asked = []
    env = dict(
        os.environ,
        CACHE_SITE=address,
        TURNSTONE_ROOT=str(root),
        TURNSTONE_SCENARIO=str(HERE.parent / "scenarios" / f"{scenario}.scn"),
        TURNSTONE_CAPTURE_DIR=str(folder),
    )
    subprocess.run(app, env=env, timeout=limit, check=False)
    done = (folder / "scenario.done").read_text()
    asked = Site.asked
    (folder / "requests.json").write_text(json.dumps(asked, indent=1))
    return done, asked


def of(asked, path):
    return [(one["status"], one["checked"] is not None, one["cookie"]) for one in asked if one["path"] == path]


def main():
    parser = argparse.ArgumentParser(description="Runs Turnstone twice with one profile and checks what a site was asked for.")
    parser.add_argument("captures", type=Path)
    parser.add_argument("app", nargs="+")
    parser.add_argument("--limit", type=int, default=300)
    args = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{server.server_port}"
    captures = args.captures.resolve()
    failures = []

    def check(what, held):
        print("ok  " if held else "FAIL", what)
        if not held:
            failures.append(what)

    with tempfile.TemporaryDirectory() as root:
        done, asked = run(args.app, "page_cache_first", address, root, captures, args.limit)
        check("the first run ends well", done.startswith("RESULT ok"))
        check("a page is asked for once, Back shows the kept copy", of(asked, "/kept.html") == [(200, False, None)])
        check("its style is asked for once", [one[:2] for one in of(asked, "/style.css")] == [(200, False)])
        check("pages are asked for compressed", all("br" in (one["encodings"] or "") for one in asked))
        pictures = of(asked, "/picture.png")
        check("a picture that must be checked is checked", all(one[1] for one in pictures[1:]) and bool(pictures))
        private = of(asked, "/private.html")
        check("an unkept page is never checked", bool(private) and not any(one[1] for one in private))

        done, asked = run(args.app, "page_cache_again", address, root, captures, args.limit)
        check("the second run ends well", done.startswith("RESULT ok"))
        kept = of(asked, "/kept.html")
        check(
            "after a restart the page is shown from disk, and only Reload asks",
            kept[:1] == [(304, True, "visited=yes")],
        )
        check("after clearing, it is asked for as new", kept[1:] == [(200, False, None)])
        check("its style is asked for only after clearing", [one[:2] for one in of(asked, "/style.css")] == [(200, False)])
        check("the picture is checked after a restart", of(asked, "/picture.png")[:1] == [(304, True, "visited=yes")])
        private = of(asked, "/private.html")
        check("the unkept page is asked for as new", bool(private) and not any(one[1] for one in private))
    server.shutdown()
    print("pictures and requests:", captures)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
