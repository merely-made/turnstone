#!/usr/bin/env python3
import argparse
import json
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
PAGE = """<!doctype html><html lang=en><title>{name}</title>
<link rel=stylesheet href=/style.css>
<h1>{name}</h1><p>This page came {way}.</p>"""
PULSE = """<!doctype html><html lang=en><title>A page that keeps asking</title>
<h1>A page that keeps asking</h1><p id=told>Not yet.</p>
<script>
setInterval(() => fetch("/pulse").then(
  () => told.textContent = "The last question was answered.",
  () => told.textContent = "The last question was not answered."), 500);
</script>"""
SCRIPT = """function FindProxyForURL(url, host) {{
  return dnsDomainIs(host, "scripted.example") ? "PROXY 127.0.0.1:{port}" : "DIRECT";
}}"""
ADDRESS, NO_SUCH_NAME = 1, 3
VIEWERS = {
    "scry": ("System webview", "scrying.web"),
    "servo": ("Servo", "graft.servo"),
    "weld": ("Chromium", "weld.chromium"),
}


def looked_up(question):
    labels, at = [], 12
    while question[at]:
        labels.append(question[at + 1 : at + 1 + question[at]].decode())
        at += 1 + question[at]
    end = at + 5
    name, kind = ".".join(labels), struct.unpack(">H", question[at + 1 : at + 3])[0]
    known = name.endswith(".example") and name != "gone.example"
    found = known and kind == ADDRESS
    head = question[:2] + struct.pack(">HHHHH", 0x8180 if known else 0x8180 | NO_SUCH_NAME, 1, found, 0, 0)
    record = struct.pack(">HHHIH", 0xC00C, ADDRESS, 1, 60, 4) + bytes([127, 0, 0, 1])
    return name, head + question[12:end] + (record if found else b"")


class Everything(BaseHTTPRequestHandler):
    asked = []

    def note(self, how, host, path):
        Everything.asked.append((how, host, path, round(time.monotonic(), 2)))

    def answer(self, status, kind, body, kept="max-age=600"):
        body = body if isinstance(body, bytes) else body.encode()
        self.send_response(status)
        self.send_header("Cache-Control", kept)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        target = urlsplit(self.path)
        through = bool(target.scheme)
        host = target.hostname or self.headers.get("Host", "").rpartition(":")[0]
        self.note("proxy" if through else "direct", host, target.path)
        if target.path == "/style.css":
            self.answer(200, "text/css", "h1 { color: rgb(40, 110, 60) }")
        elif target.path == "/pulse":
            self.answer(200, "text/plain", "yes", "no-store")
        elif target.path == "/pulse.html":
            self.answer(200, "text/html; charset=utf-8", PULSE, "no-store")
        elif target.path == "/proxy.pac":
            port = self.server.server_port
            self.answer(200, "application/x-ns-proxy-autoconfig", SCRIPT.format(port=port))
        elif target.path in ("/", "/again", "/later.html"):
            way = "through the proxy" if through else "straight from its server"
            name = "Later" if target.path == "/later.html" else host.partition(".")[0].capitalize()
            self.answer(200, "text/html; charset=utf-8", PAGE.format(name=name, way=way))
        else:
            self.answer(404, "text/plain", "")

    def do_POST(self):
        name, answer = looked_up(self.rfile.read(int(self.headers["Content-Length"])))
        self.note("names", name, self.path)
        self.answer(200, "application/dns-message", answer)

    def log_message(self, *_):
        pass


def own_address():
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
        probe.connect(("192.0.2.1", 9))
        return probe.getsockname()[0]


def main():
    parser = argparse.ArgumentParser(description="Runs Turnstone with a made up proxy, proxy script and name service and checks what each was asked for.")
    parser.add_argument("captures", type=Path)
    parser.add_argument("app", nargs="+")
    parser.add_argument("--limit", type=int, default=300)
    parser.add_argument("--viewer", choices=VIEWERS, help="look at offline mode in this web view, instead of the settings in Turnstone's own engine")
    args = parser.parse_args()
    server = ThreadingHTTPServer(("", 0), Everything)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_port
    captures = args.captures.resolve()
    captures.mkdir(parents=True, exist_ok=True)
    label, engine = VIEWERS.get(args.viewer, ("", ""))
    scenario = "network_settings_hosted.scn" if args.viewer else "network_settings.scn"
    host = own_address() if args.viewer else "127.0.0.1"
    failures = []

    def check(what, held):
        print("ok  " if held else "FAIL", what)
        if not held:
            failures.append(what)

    with tempfile.TemporaryDirectory() as root:
        env = dict(
            os.environ,
            PROXY=f"127.0.0.1:{port}",
            PORT=str(port),
            SITE=f"http://{host}:{port}",
            HOSTED_LABEL=label,
            HOSTED_ENGINE=engine,
            TURNSTONE_ROOT=root,
            TURNSTONE_SCENARIO=str(HERE.parent / "scenarios" / scenario),
            TURNSTONE_CAPTURE_DIR=str(captures),
        )
        for name in ("http_proxy", "https_proxy", "all_proxy", "no_proxy"):
            env.pop(name, None)
            env.pop(name.upper(), None)
        subprocess.run(args.app, env=env, timeout=args.limit, check=False)
    server.shutdown()
    asked = Everything.asked
    (captures / "requests.json").write_text(json.dumps(asked, indent=1))
    check("the run ends well", (captures / "scenario.done").read_text().startswith("RESULT ok"))

    def times(how, host, path="/"):
        return [when for h, n, p, when in asked if (h, n, p) == (how, host, path)]

    if args.viewer:
        pulses = times("direct", host, "/pulse")
        gaps = [late - early for early, late in zip(pulses, pulses[1:])]
        check("the page asks again and again", len(pulses) > 8)
        check("it is not answered while offline mode is on", max(gaps, default=0) > 3)
        check("and is again afterwards", bool(gaps) and gaps.index(max(gaps)) < len(gaps) - 3)
        check("reloading it offline asks nobody", len(times("direct", host, "/pulse.html")) == 2)
        check("a page opened offline is asked for once Turnstone is online", bool(times("direct", host, "/later.html")))
    else:
        named = {name for how, name, _, _ in asked if how == "names"}
        check("a page is asked of the proxy", len(times("proxy", "news.example")) == 1)
        check("and so is its style sheet", bool(times("proxy", "news.example", "/style.css")))
        check("offline, a page that isn't kept is not asked for", len(times("proxy", "later.example")) == 1)
        check("the proxy script sends one site to the proxy", bool(times("proxy", "scripted.example")))
        check("and the other straight to its server", bool(times("direct", "direct.example")))
        check("the proxy never hears of that one", not times("proxy", "direct.example"))
        check("the name service is asked for the address of a server", "direct.example" in named)
        check("but not for sites behind the proxy", bool(times("proxy", "scripted.example", "/again")) and "scripted.example" not in named)
    print("pictures and requests:", captures)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
