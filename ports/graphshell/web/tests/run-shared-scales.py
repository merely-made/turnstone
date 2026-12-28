"""Check native readbacks and/or a local Chrome page with real device scaling.

Needs Pillow and websockets. See README for builds. Does not use page zoom.
"""
import argparse
import base64
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
import itertools
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import threading
import time
from urllib.request import urlopen

from PIL import Image


SCALES = (0.75, 1, 1.5, 2)
SURFACES = ("swatch", "map", "board")


def check(condition, message):
    if not condition:
        raise AssertionError(message)


def painted_bounds(png, row):
    # Measure body edges, not the card shadow or the swatch's larger button.
    # Look for a coherent colour step across a strip, not a single text pixel.
    im = Image.open(png).convert("RGB")
    scale = row["scale"]
    left, top, right, bottom = row["semantic"]
    middle = [(left + right) / 2, (top + bottom) / 2]
    radius = [5 * scale] * 2 if row["surface"] == "swatch" else [
        (right - left) / 2, (bottom - top) / 2]
    expected = [middle[i % 2] + (-1 if i < 2 else 1) * radius[i % 2] for i in range(4)]

    def edge(index, near):
        axis = index % 2
        mid = int(middle[1 - axis])
        half = min(6, int(radius[1 - axis] * .18))
        def color(x):
            samples = [im.getpixel((x, t) if axis == 0 else (t, x))
                       for t in range(mid - half, mid + half + 1)]
            return list(map(statistics.median, zip(*samples)))
        def delta(x):
            return max(abs(a - b) for a, b in zip(color(x - 1), color(x)))
        window = min(6, round(radius[axis] * .75))
        peak = max(range(round(near) - window, round(near) + window + 1), key=delta)
        check(delta(peak) >= 5, (png, "missing painted edge", index, near, delta(peak)))
        return peak

    return [edge(i, x) for i, x in enumerate(expected)], expected


def compare(path):
    row = json.loads(path.read_text())
    earlier = row["earlier"]
    painted, expected = painted_bounds(path.with_suffix(".png"), row)
    print(path.stem, "pixels", painted, "expected", [round(x, 2) for x in expected],
          "picks", row["pick"], "semantic", [round(x, 2) for x in row["semantic"]], flush=True)
    def matches(target):
        return (target["frame"] == row["frame"]
                and max(abs(a-b) for a,b in zip(target["pick"], row["semantic"])) <= 1.1
                and max(abs(a-b) for a,b in zip(painted, expected)) <= 1.5)
    check(matches(row), f"{path}: paint, semantic or pick mismatch")
    shifted = dict(row, pick=[x + 3 if i % 2 == 0 else x for i,x in enumerate(row["pick"])])
    check(not matches(shifted), "accepted +3 physical px")
    check(earlier["frame"] < row["frame"] and not matches(earlier), "accepted old target")


class Server(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


class Browser:
    def __init__(self, socket):
        self.socket = socket
        self.seq = itertools.count()
        self.events = []

    def send(self, method, **params):
        n = next(self.seq)
        self.socket.send(json.dumps(dict(id=n, method=method, params=params)))
        while True:
            reply = json.loads(self.socket.recv(timeout=120))
            if reply.get("id") == n:
                check("error" not in reply, reply.get("error"))
                return reply["result"]
            if reply.get("method") in ("Runtime.exceptionThrown", "Runtime.consoleAPICalled"):
                self.events.append(str(reply)[:1200])
                self.events = self.events[-8:]

    def evaluate(self, expression):
        reply = self.send("Runtime.evaluate", expression=expression, returnByValue=True,
                          awaitPromise=True, timeout=90000)
        check("exceptionDetails" not in reply, (reply, self.events))
        return reply["result"].get("value")

    def click(self, x, y):
        for action in ("mousePressed", "mouseReleased"):
            self.send("Input.dispatchMouseEvent", type=action, button="left", clickCount=1,
                      x=x, y=y, buttons=int(action == "mousePressed"))
        self.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))")

    def control(self, name):
        buttons = self.evaluate("""Array.from(document.querySelectorAll(
            '[data-cambium-mirror] :is(button,[role=button])'), node => {
              const r = node.getBoundingClientRect();
              return [(node.ariaLabel || node.textContent).trim(), r.x+r.width/2,
                r.y+r.height/2, node.disabled || node.ariaDisabled === 'true'];
            })""")
        matches = [btn for btn in buttons if btn[0] == name and not btn[3]]
        check(len(matches) == 1, (name, buttons[:30]))
        return matches[0][1:3]

    def exercise_input(self, row, path):
        left, top, right, bottom = row["semantic"]
        x, y = (left + right) / (2 * row["dpr"]), (top + bottom) / (2 * row["dpr"])
        self.click(x, y)
        if row["surface"] == "board":
            self.board_input(row, x, y, path)
        if row["surface"] == "swatch":
            check(self.evaluate("graphshell.dataset.hit") == row["name"], "swatch click")
        if row["surface"] == "map":
            self.click(*self.control("View controls"))
            self.control("Fit selection")
            self.click(*self.control("Focus neighbors"))
            leave = self.control("Leave focus")
            shot = self.send("Page.captureScreenshot", format="png", fromSurface=True)
            path.with_name("focused.png").write_bytes(base64.b64decode(shot["data"]))
            self.click(*leave)
            self.control("Focus neighbors")

    def board_input(self, row, x, y, path):
        index = int(row["name"])
        target = str(index)
        clicked = self.evaluate("measure()")
        check(clicked["board"]["selected"] == [target] and clicked["board"]["focus"] == target,
              ("board click", clicked))
        for action in ("keyDown", "keyUp"):
            self.send("Input.dispatchKeyEvent", type=action, key="ArrowRight", code="ArrowRight",
                      windowsVirtualKeyCode=39)
        keyed = self.evaluate("measure()")
        check(keyed["board"]["focus"] == str(index + 1) and keyed["board"]["selected"] == [target],
              ("board key", keyed))
        self.send("Emulation.setTouchEmulationEnabled", enabled=True)
        try:
            def touch(action, dx=0):
                points = [] if action == "touchCancel" else [{"x": x+dx, "y": y, "id": 1}]
                self.send("Input.dispatchTouchEvent", type=action, touchPoints=points)
            touch("touchStart")
            touch("touchMove", 24)
            moved = self.evaluate("measure()")
            touch("touchCancel")
            cancelled = self.evaluate("measure()")
            for bounds in ("pick", "semantic"):
                expected = [v + dx for v, dx in zip(keyed[bounds], (24, 0, 24, 0))]
                check(moved[bounds] == expected and cancelled[bounds] == keyed[bounds],
                      ("touch move/cancel", bounds, keyed, moved, cancelled))
        finally:
            self.send("Emulation.setTouchEmulationEnabled", enabled=False)
        self.evaluate(f"replaceOffer({index})")
        edited = self.evaluate("measure()")
        check(edited["name"] == f"A{index:03}" and
              edited["board"] == dict(keyed["board"], revision=row["board"]["revision"] + 1),
              ("replacement offer", row, edited))
        check(edited["pick"] == cancelled["pick"] and edited["semantic"] == cancelled["semantic"],
              ("offer moved the target", cancelled, edited))
        path.with_name("board-input.json").write_text(json.dumps(
            [clicked, keyed, moved, cancelled, edited], indent=2))
        print("Board: click, arrow, touch drag/cancel, replacement offer passed")

    def product(self, url, out):
        self.send("Emulation.setDeviceMetricsOverride", width=1440, height=960, mobile=False,
                  deviceScaleFactor=1)
        for name in ("saved_edit", "saved_reopen", "scene_controls",
                     "projection_controls", "practice_controls"):
            app = "" if name == "practice_controls" else "&app=local"
            self.send("Page.navigate", url=url + "?render_backend=webgl2" + app + "&surface=product&run=" + name)
            for _ in range(300):
                time.sleep(.2)
                if self.evaluate("typeof window.replay === 'function' && location.search.endsWith(" +
                                 json.dumps("run=" + name) + ")"):
                    break
            else:
                raise RuntimeError((name, self.events))
            self.evaluate(f"replay('p4_tree_{name}')")
            until = time.monotonic() + 300
            while time.monotonic() < until:
                if self.evaluate("document.body.dataset.scenario") in ("ok", "fail"):
                    break
                time.sleep(.25)
            result = self.evaluate("[document.body.dataset.scenario, "
                                   "document.getElementById('scenario-log').textContent]")
            (out / (name + ".json")).write_text(json.dumps(result))
            check(result[0] == "ok", (name, result, self.events))
            print("Product:", name, "passed")

    def run(self, url, surface, scale, path):
        self.events.clear()
        self.send("Emulation.setDeviceMetricsOverride", width=1200, height=800, mobile=False,
                  deviceScaleFactor=scale)
        self.send("Page.navigate", url=url + "?render_backend=webgl2&nodes=1&seed=1&surface=" + surface)
        for _ in range(300):
            time.sleep(.2)
            if self.evaluate("typeof window.measure === 'function' && graphshell.dataset.sharedScale === "
                             + json.dumps(surface)):
                break
        else:
            raise RuntimeError((self.evaluate("document.documentElement.outerHTML.slice(0,1100)"), self.events))
        earlier = self.evaluate("measure()")
        row = self.evaluate("measure()")
        row["earlier"] = earlier
        check(row["scale"] == scale == row["dpr"], ("unexpected device scale", row))
        image = self.send("Page.captureScreenshot", format="png", fromSurface=True)
        path.with_suffix(".png").write_bytes(base64.b64decode(image["data"]))
        check(Image.open(path.with_suffix(".png")).size == (1200 * scale, 800 * scale),
              "wrong physical raster dimensions")
        path.write_text(json.dumps(row, indent=2))
        compare(path)
        if scale == 1:
            self.exercise_input(row, path)


def web(args, rows):
    from websockets.sync.client import connect
    root = Path(__file__).resolve().parents[1]
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Server, directory=str(root)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}/tests/shared-scales.html"
    with tempfile.TemporaryDirectory(dir=args.web, ignore_cleanup_errors=True) as profile:
        process = subprocess.Popen([
            args.chrome, "--headless=new", "--no-first-run", "--no-default-browser-check",
            "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--remote-debugging-port=0",
            "--user-data-dir=" + profile, "about:blank"
        ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        try:
            port_file = Path(profile) / "DevToolsActivePort"
            for _ in range(150):
                if port_file.exists():
                    break
                time.sleep(.1)
            port = port_file.read_text().splitlines()[0]
            with urlopen(f"http://127.0.0.1:{port}/json/list") as response:
                target = next(t for t in json.load(response) if t["type"] == "page")
            with connect(target["webSocketDebuggerUrl"], max_size=16 << 20, proxy=None) as sock:
                browser = Browser(sock)
                browser.send("Runtime.enable")
                try:
                    for name, scale, filename in rows:
                        browser.run(url, name, scale, args.web / filename)
                    if args.product:
                        browser.product(url, args.web)
                finally:
                    browser.send("Browser.close")
        finally:
            server.shutdown()
            try:
                process.wait(timeout=60)
            except subprocess.TimeoutExpired:
                process.terminate()
                process.wait(timeout=60)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--native", type=Path)
    parser.add_argument("--web", type=Path)
    parser.add_argument("--product", action="store_true", help="also replay the saved graph scenarios")
    parser.add_argument("--chrome")
    parser.add_argument("--surface", choices=SURFACES)
    parser.add_argument("--scale", type=float, choices=SCALES)
    args = parser.parse_args()
    rows = [(surface, scale, f"{surface}-{round(100 * scale)}.json")
            for scale in SCALES if args.scale in (None, scale)
            for surface in SURFACES if args.surface in (None, surface)]
    if not (args.native or args.web):
        parser.error("supply --native or --web")
    if args.native:
        for _, _, name in rows:
            compare(args.native / name)
    if args.web:
        if not args.chrome:
            parser.error("--web requires --chrome")
        args.web.mkdir(exist_ok=False)
        web(args, rows)
