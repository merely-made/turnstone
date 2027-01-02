"""Exercise the packaged Turnstone app via the browser accessibility mirror
and real input. Run from web/ after wasm-bindgen. Needs Pillow and websockets.
"""

import argparse
import base64
import json
import os
import runpy
import subprocess
import tempfile
import threading
import time
from functools import partial
from http.server import ThreadingHTTPServer
from pathlib import Path
from urllib.request import urlopen

from websockets.sync.client import connect

shared = runpy.run_path(str(Path(__file__).with_name("run-shared-scales.py")))
CommandWorkspaces = runpy.run_path(str(Path(__file__).with_name("command_workspaces.py")))["CommandWorkspaces"]
root = Path(__file__).resolve().parents[1]


ReadingControls = runpy.run_path(str(Path(__file__).with_name("reading_controls.py")))["ReadingControls"]


JointControls = runpy.run_path(str(Path(__file__).with_name("joint_controls.py")))["JointControls"]


FileControls = runpy.run_path(str(Path(__file__).with_name("file_controls.py")))["FileControls"]


class Product(JointControls, FileControls, ReadingControls, CommandWorkspaces, shared["Browser"]):
    def ready(self):
        for _ in range(480):
            time.sleep(0.25)
            if self.evaluate(
                "document.querySelector('[data-turnstone]')?.dataset.ready === 'true'"
            ):
                self.wait("Settings")
                return
            if self.evaluate(
                "document.querySelector('#startup')?.textContent.includes('could not')"
            ):
                break
        raise AssertionError(
            (self.evaluate("document.body.innerText.slice(0,500)"), self.events)
        )

    def settle(self, delay=0.17):
        time.sleep(delay)
        self.evaluate(
            "new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(true))))"
        )

    def size(self, width, height, scale):
        self.height = height
        self.send(
            "Emulation.setDeviceMetricsOverride",
            width=width,
            height=height,
            mobile=False,
            deviceScaleFactor=scale,
        )
        self.settle()

    def nodes(self):
        return self.evaluate("""Array.from(document.querySelectorAll(
          '[data-cambium-mirror] :is(button,input,textarea,[role=button],[role=textbox])'), n=>{
            const r=n.getBoundingClientRect();
            return [(n.ariaLabel||n.textContent).trim(),Math.round(r.x+r.width/2),
              Math.round(r.y+r.height/2),n.getAttribute('role')||n.localName,
              n.disabled||n.ariaDisabled==='true',n.value||''];
        })""")

    def matches(self, name):
        return [r for r in self.nodes() if r[0] == name]

    def wait(self, name, visible=True):
        for _ in range(25):
            found = self.matches(name)
            if bool(found) == visible:
                return found
            time.sleep(0.2)
        raise AssertionError((name, visible, self.nodes()[:65], self.events))

    def shot(self, name):
        img = self.send("Page.captureScreenshot", format="png", fromSurface=True)
        (self.out / (name + ".png")).write_bytes(base64.b64decode(img["data"]))

    def point(self, name, index=0, secondary=False):
        matches = self.wait(name)
        for step in range(10):
            row = (self.matches(name) if step else matches)[index]
            assert secondary or not row[4], row
            h = self.height
            if 0 < row[2] < h - 5:
                return row[1:3]
            self.send(
                "Input.dispatchMouseEvent",
                type="mouseWheel",
                x=350,
                y=h * 0.6,
                deltaX=0,
                deltaY=row[2] - h * 0.4,
            )
            self.settle()
        raise AssertionError(row)

    def hit(self, name, index=0):
        print("Input:", ascii(name), index, flush=True)
        self.click(*self.point(name, index))
        # A rail switch saves the workspace. Until its acknowledgement the
        # workspace deliberately refuses command menus and selection changes.
        if name in (
            "Map",
            "Settings",
            "Memory",
            "Places / Co-op",
            "Inspect",
            "Arrange",
        ):
            for _ in range(60):
                if self.evaluate("""document.querySelector('[data-turnstone]')
                         .dataset.writerBusy === 'false'"""):
                    break
                time.sleep(0.15)
            else:
                raise AssertionError("Workspace still saving after " + name)

    def drag(self, source, destination, cancel=False):
        x, y = self.point(source)
        l, t = self.point(destination)
        self.send(
            "Input.dispatchMouseEvent",
            type="mousePressed",
            button="left",
            x=x,
            y=y,
            buttons=1,
            clickCount=1,
        )
        self.send(
            "Input.dispatchMouseEvent",
            type="mouseMoved",
            button="left",
            x=l,
            y=t,
            buttons=1,
        )
        if cancel:
            self.key("Escape", "Escape", 27)
        self.send(
            "Input.dispatchMouseEvent",
            type="mouseReleased",
            button="left",
            x=l,
            y=t,
            buttons=0,
            clickCount=1,
        )
        self.settle(0.5)

    def gesture(self, name, kind):
        x, y = self.point(name, secondary=kind == "secondary")
        if kind == "wheel":
            self.send(
                "Input.dispatchMouseEvent",
                type="mouseWheel",
                x=x,
                y=y,
                deltaX=0,
                deltaY=-60,
            )
        else:
            button = "right" if kind == "secondary" else "left"
            self.send(
                "Input.dispatchMouseEvent",
                type="mousePressed",
                button=button,
                x=x,
                y=y,
                buttons=2 if button == "right" else 1,
                clickCount=1,
            )
            if kind == "hold":
                time.sleep(0.75)
            if kind == "cancel":
                x += 150
                self.send(
                    "Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y, buttons=1
                )
            self.send(
                "Input.dispatchMouseEvent",
                type="mouseReleased",
                button=button,
                x=x,
                y=y,
                buttons=0,
                clickCount=1,
            )
        self.settle()

    def key(self, key, code, vk, mods=0):
        for kind in ["keyDown", "keyUp"]:
            self.send(
                "Input.dispatchKeyEvent",
                type=kind,
                key=key,
                code=code,
                windowsVirtualKeyCode=vk,
                modifiers=mods,
            )
        self.settle()

    def fill(self, name, value):
        self.hit(name)
        if self.matches(name)[0][5]:
            self.key("a", "KeyA", 65, 2)
        self.send("Input.insertText", text=value)
        self.settle()

    def record(self, change_revision=False):
        # The sole writer has saved; emulate a second writer only in this
        # disposable profile to check the optimistic revision guard.
        return self.evaluate(
            """(async advance=>{
          const request = r=>new Promise((ok,fail)=>{
            r.onsuccess=()=>ok(r.result); r.onerror=()=>fail(r.error);
          });
          const db=await request(indexedDB.open("turnstone-local-v1"));
          const tx=db.transaction("muniment", advance?"readwrite":"readonly");
          const store=tx.objectStore("muniment");
          const keys=await request(store.getAllKeys());
          const key=keys.find(k=>String(k).includes("turnstone/controls/v1/"));
          if (!key) throw Error("missing personal record");
          const value=JSON.parse(new TextDecoder().decode(await request(store.get(key))));
          if(advance){
            value.layout.revision++;
            await request(store.put(new TextEncoder().encode(JSON.stringify(value)),key));
          }
          db.close();
          return value;
        })("""
            + json.dumps(change_revision)
            + ")"
        )

    def decks(self):
        for label in ["Memory", "Places / Co-op", "Inspect", "Arrange"]:
            self.hit(label)
            self.hit("Find and arrange")
            self.wait("Find in this pane")
            if label == "Memory":
                self.fill("Find in this pane", "History")
                self.fill("Query name", "Visits")
                self.hit("Save query")
                self.wait("Visits")
                self.hit("All sections")
                self.hit("Visits")
                self.shot("memory")
            self.hit("Done")
        self.hit("Settings")
        print("Memory, Places, Inspect and Arrange block editors passed", flush=True)

    def groups(self):
        self.hit("Customize")
        self.hit("Back and Forward")
        self.hit("Secondary click")
        self.fill("Secondary click", "ui:customize")
        self.hit("Apply")
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        back = next(n[0] for n in self.nodes() if n[0].startswith("Back"))
        # An unavailable primary step need not disable its secondary action.
        self.gesture(back, "secondary")
        self.wait("New button")
        self.hit("New button")
        self.fill("Label", "First")
        self.fill("Icon or mark", "F")
        self.fill("Click", "ui:customize")
        self.hit("Add region")
        self.fill("Label", "Second")
        self.fill("Icon or mark", "S")
        self.fill("Click", "view:fit")
        self.hit("Row")
        self.hit("Column")
        self.hit("Apply")
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        self.wait("New button", False)
        first = self.point("First")
        second = self.point("Second")
        assert first != second
        self.hit("Second")
        self.wait("New button", False)
        self.hit("First")
        self.wait("New button")
        self.shot("regions")
        self.hit("Restore navigation")
        self.settle(0.5)
        assert not self.record()["layout"]["compass"]["back"]["secondary"]
        self.hit("Done")
        self.wait("Customize")
        self.hit("Map")
        print("History rebinding and two distinct wedge hits passed", flush=True)

    def negative(self):
        self.hit("Customize")
        self.hit("New button")
        self.fill("Label", "Refusal")
        self.hit("New script")
        self.fill("Script name", "Grant check")
        self.fill("Lua source", 'command("ui:customize",""); command("view:fit","")')
        self.fill("Allowed command IDs (space separated)", "ui:customize")
        self.hit("Apply")
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        self.wait("New button", False)
        self.hit("Refusal")
        self.wait("New button", False)
        self.hit("Settings")
        self.wait("Edit layout")
        assert self.evaluate("""[...document.querySelectorAll('[data-cambium-mirror] *')]
            .some(n=>n.textContent.includes('not granted'))""")
        self.shot("refused")
        print("An ungranted second call prevented the first action", flush=True)

    def exercise(self, url, out):
        self.out = out
        self.size(1440, 1200, 1)
        self.send("Page.navigate", url=url)
        self.ready()
        self.hit("Settings")
        self.shot("settings")
        self.hit("Edit layout")
        self.hit("Hide")
        self.hit("Done")
        self.wait("Titles and addresses", False)
        self.fill("Search settings", "address bar")
        self.shot("search")
        self.hit("Titles and addresses")
        self.wait("Addresses only")
        self.hit("Search options")
        self.fill("Name a query or pane", "My pane")
        self.hit("New pane")
        self.wait("My pane")
        self.fill("Name a query or pane", "Address results")
        self.hit("Save query")
        self.wait("Address results")
        self.hit("Pin")
        self.wait("Unpin")
        self.hit("Exclude", 1)
        self.wait("8 suggestions", False)
        # A drag copies the reference without detaching the live query.
        self.drag("Add to pane", "My pane", cancel=True)
        assert not self.record()["layout"]["panels"][0]["blocks"]
        self.drag("Add to pane", "My pane")
        assert len(self.record()["layout"]["panels"][0]["blocks"]) == 1
        self.hit("My pane")
        self.hit("Addresses only")
        self.wait("Titles and addresses")
        self.hit("Address results")
        self.wait("Titles and addresses")
        self.shot("query")
        self.hit("All sections")
        self.wait("Titles and addresses", False)
        print(
            "Settings, hidden source, saved query and independent placement passed",
            flush=True,
        )

        self.hit("Customize")
        self.hit("New button")
        self.fill("Label", "Personal")
        self.fill("Click", "view:fit")
        self.fill("Shortcut", "Ctrl+Alt+Y")
        self.hit("Hold")
        self.fill("Hold", "ui:customize")
        self.hit("Secondary click")
        self.fill("Secondary click", "ui:customize")
        self.hit("Wheel up")
        self.fill("Wheel up", "ui:customize")
        self.hit("New script")
        self.fill("Script name", "Open my controls")
        self.fill("Lua source", 'command("ui:customize", "")')
        self.fill("Allowed command IDs (space separated)", "ui:customize")
        self.shot("draft")
        self.hit("Apply")
        self.wait("New button")
        first = self.record()
        assert len(first["scripts"]) == 1
        assert len(first["layout"]["toolbar"]) == 1
        self.hit("Done")
        self.hit("Map")
        self.wait("Personal")
        self.gesture("Personal", "cancel")
        self.wait("New button", False)
        for gesture in ("hold", "secondary", "wheel"):
            print("Gesture:", gesture, flush=True)
            self.gesture("Personal", gesture)
            self.wait("New button")
            self.hit("Done")
            self.hit("Map")
        self.hit("Personal")
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        self.wait("New button", False)
        self.key("y", "KeyY", 89, 3)
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        print(
            "Press, hold, secondary, wheel, shortcut and cancellation passed",
            flush=True,
        )

        self.settle(0.5)
        self.key("k", "KeyK", 75, 2)
        self.fill("Search commands", "Open my controls")
        self.shot("commands")
        self.hit("Open my controls")
        self.wait("New button")
        self.hit("Done")
        self.hit("Map")
        print("Named script via command menu passed", flush=True)

        self.send("Page.reload")
        self.settle(0.6)
        self.ready()
        self.wait("Personal")
        self.size(1200, 800, 2)
        self.shot("hidpi")
        self.hit("Personal")
        self.wait("New button")
        self.hit("Done")
        self.hit("Address results")
        self.wait("Unpin")
        self.wait("8 suggestions", False)
        self.hit("Map")
        self.size(680, 750, 1)
        self.hit("Panes")
        self.shot("compact")
        self.hit("Personal")
        self.wait("New button")
        print("Reload, high-DPI and compact placement passed", flush=True)
        self.size(1440, 1200, 1)
        self.hit("Done")
        self.hit("Address results")
        self.hit("All sections")
        self.decks()
        self.groups()
        self.hit("Settings")
        self.negative()
        self.hit("Address results")
        previous = self.record(True)
        self.hit("Titles and addresses")
        self.settle(0.5)
        self.wait("Addresses only", False)
        assert self.record() == previous
        assert self.evaluate("""[...document.querySelectorAll('[data-cambium-mirror] *')]
            .some(n=>n.textContent.includes('Layout changed in another window'))""")
        self.shot("stale")
        self.send("Page.enable")
        self.send(
            "Page.addScriptToEvaluateOnNewDocument",
            source='window.graphshellViewRole="follower"',
        )
        self.send("Page.reload")
        self.settle(0.6)
        self.ready()
        assert self.evaluate("window.graphshellViewRole === 'follower'")
        self.hit("Settings")
        self.hit("Address results")
        self.hit("Titles and addresses")
        self.settle(0.5)
        self.wait("Addresses only", False)
        assert self.record() == previous
        assert self.evaluate("""[...document.querySelectorAll('[data-cambium-mirror] *')]
            .some(n=>n.textContent.includes('Read-only workspace'))""")
        self.shot("readonly")
        print("Stale revision and read-only writer refusals passed", flush=True)


def run(args):
    args.out.mkdir(parents=True, exist_ok=True)

    class Server(shared["Server"]):
        # Some Windows MIME registries serve .mjs as text/plain, which
        # prevents the packaged notebook reviewer from loading at all.
        extensions_map = {**shared["Server"].extensions_map, ".mjs": "text/javascript"}

        def end_headers(self):
            if self.path.endswith("/authoring/execute.mjs"):
                self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'self' blob: 'wasm-unsafe-eval'; connect-src 'none'; worker-src 'none'")
            if self.path.endswith("/authoring/translate.mjs"):
                self.send_header("Content-Security-Policy", "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; worker-src 'none'")
            super().end_headers()

        def translate_path(self, path):
            source = Path(super().translate_path(path))
            if source.is_relative_to(root / "pkg"):
                return str(args.pkg / source.relative_to(root / "pkg"))
            return str(source)

    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Server, directory=str(root)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_port}/turnstone.html?render_backend=webgl2"
    with tempfile.TemporaryDirectory(
        dir=args.out, ignore_cleanup_errors=True
    ) as profile:
        process = subprocess.Popen(
            [
                args.chrome,
                "--headless=new",
                "--no-first-run",
                "--no-default-browser-check",
                *args.renderer,
                "--remote-debugging-port=0",
                "--user-data-dir=" + profile,
                "about:blank",
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
        )
        try:
            port_file = Path(profile) / "DevToolsActivePort"
            for _ in range(150):
                if port_file.exists():
                    break
                time.sleep(0.1)
            port = port_file.read_text().splitlines()[0]
            with urlopen(f"http://127.0.0.1:{port}/json/list") as response:
                target = next(t for t in json.load(response) if t["type"] == "page")
            with connect(
                target["webSocketDebuggerUrl"], max_size=16 << 20, proxy=None
            ) as sock:
                browser = Product(sock)
                browser.debug_port = port
                browser.send("Runtime.enable")
                try:
                    exercise = browser.workspaces if args.workspaces else browser.exercise
                    if args.reading_failures:
                        exercise = browser.reading_failures
                    if args.reading:
                        exercise = browser.reading
                    if args.joint:
                        exercise = browser.joint
                    if args.parity:
                        exercise = partial(browser.parity, mode=args.parity)
                    (browser.bindings if args.bindings else exercise)(url, args.out)
                except Exception:
                    browser.shot("failure")
                    print(browser.events[-3:], flush=True)
                    raise
                finally:
                    browser.send("Browser.close")
        finally:
            server.shutdown()
            process.wait(timeout=60)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--reading-failures", action="store_true")
    parser.add_argument("--reading", action="store_true")
    parser.add_argument("--joint", action="store_true")
    parser.add_argument("--parity", choices=["dock", "blocked", "window", "settings", "target", "files", "typed", "direct"])
    parser.add_argument("--bindings", action="store_true")
    parser.add_argument("--workspaces", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--chrome", required=True)
    parser.add_argument("--pkg", type=Path, default=root / "pkg")
    parser.add_argument(
        "--software",
        action="store_true",
        help="Force SwiftShader instead of the host GPU",
    )
    args = parser.parse_args()
    args.renderer = (
        ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"]
        if args.software
        else ["--enable-gpu"]
    )
    run(args)
