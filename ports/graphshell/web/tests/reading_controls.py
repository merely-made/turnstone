"""Drive the packaged Read and browser-local Knot owner through real input."""
import hashlib
import json
import time


class ReadingControls:
    def pick_file(self):
        self.hit("Panes")
        self.hit("Document tools")
        self.hit("Add an object")
        # Supply the file through the real intake callback without an OS picker.
        self.evaluate("""(() => {
          const show = HTMLInputElement.prototype.click;
          HTMLInputElement.prototype.click = function() {
            if (this.type !== 'file') return show.call(this);
            HTMLInputElement.prototype.click = show;
            const files = new DataTransfer();
            files.items.add(new File(["# Field notes\\n\\nThe red kite followed the river.\\n\\nDaisies and café tables.\\n\\n" +
              "Branches over the water. ".repeat(70)],"river.md",{type:"text/markdown"}));
            this.files = files.files;
            queueMicrotask(()=>this.dispatchEvent(new Event("change",{bubbles:true})));
          };
          return true;
        })()""")
        self.send("Input.dispatchMouseEvent",type="mouseWheel",x=218,y=185,deltaX=0,deltaY=240)
        self.settle()
        self.hit("Choose a file")
        self.settle(2)

    def assert_linked(self):
        # This label is projected only for the directed assertion held
        # under the selected persona, not simply for a note reference.
        assert self.evaluate("""[...document.querySelectorAll('[data-cambium-mirror] *')]
            .some(n=>n.textContent.includes('Sources linked on Map: 1'))""")

    def graph_record(self, note):
        return self.evaluate("""(async id => {
          const request = r=>new Promise((ok,fail)=>{
            r.onsuccess=()=>ok(r.result); r.onerror=()=>fail(r.error);
          });
          const db=await request(indexedDB.open("turnstone-local-v1"));
          const store=db.transaction("muniment").objectStore("muniment");
          const [keys, values]=await Promise.all([request(store.getAllKeys()),request(store.getAll())]);
          db.close();
          const retained=values.map((v,i)=>String(keys[i]).includes("turnstone/knot/")?"":new TextDecoder().decode(v));
          return ["knot://local/"+id+".md","Field list","The red kite"].map(s=>retained.filter(v=>v.includes(s)).length);
        })(""" + json.dumps(note) + ")")

    def book_record(self, change=False):
        return self.evaluate("""(async change => {
          const request = r => new Promise((ok, fail) => {
            r.onsuccess = () => ok(r.result); r.onerror = () => fail(r.error);
          });
          const db = await request(indexedDB.open("turnstone-local-v1"));
          const store = db.transaction("muniment",change?"readwrite":"readonly").objectStore("muniment");
          const keys = await request(store.getAllKeys());
          const key = keys.find(k=>String(k).includes("turnstone/knot/v1/"));
          if(!key) throw Error("No notebook");
          const book = JSON.parse(new TextDecoder().decode(await request(store.get(key))));
          if (change) {
            const n=book.notes.find(n=>n.id===book.pin);
            n.source+=" Other writer."; n.revision++;
            await request(store.put(new TextEncoder().encode(JSON.stringify(book)),key));
          }
          db.close();
          return book;
        })(""" + json.dumps(change) + ")")

    def checked_note(self, title, rev, count, after="New note"):
        self.wait(after)
        book = self.book_record()
        note = next(n for n in book["notes"] if n["title"] == title)
        r = book["last"]
        assert r["note"] == note["id"]
        assert r["base"] == rev - 1 and r["installed"] == note["revision"] == rev
        assert len(note["passages"]) == r["citations"] == count
        source = note["source"].encode()
        assert hashlib.sha256(source).hexdigest() == r["sha256"]
        for entry in note["passages"]:
            pos = entry["range"]
            body = source[pos["start"]:pos["end"]].decode()
            assert entry["source"]["text"] in body, entry
            assert entry["source"]["target"]["edition"]["resource"] in body
            assert entry["evidence_uri"]
        print("Verified note, citation and receipt:", title, rev, count)
        return book, note

    def choose_passage(self, command, find):
        self.hit(command)
        for _ in range(25):
            for row in self.nodes():
                if find in row[0]:
                    self.hit(row[0])
                    return
            time.sleep(0.2)
        raise AssertionError((find, self.nodes()))

    def check_save(self):
        self.hit("Knot notebook")
        self.hit("New note")
        self.fill("Note title", "Birds")
        self.fill("Note text", "Field list")
        self.hit("Save and pin")
        first, n = self.checked_note("Birds", 1, 0)
        assert n["source"] == "Field list" and n["id"] == first["pin"]
        self.choose_passage("Clip to notebook", "red kite")
        self.wait("Confirm clip")
        self.shot("review")
        self.hit("Confirm clip")
        saved, n = self.checked_note("Birds", 2, 1)
        assert n["source"].count("red kite") == 1 and saved["pin"] == first["pin"]
        self.shot("saved")
        self.choose_passage("Choose clip destination", "Daisies")
        self.fill("Note title", "Other")
        self.hit("Use new note")
        self.hit("Confirm clip")
        other, n = self.checked_note("Other", 1, 1)
        assert "café" in n["source"] and first["pin"] == other["pin"] != n["id"]
        self.choose_passage("Clip and link", "Field notes")
        self.wait("Confirm clip and link")
        self.shot("compound")
        self.hit("Cancel")
        assert self.book_record() == other
        self.choose_passage("Clip and link", "Field notes")
        self.hit("Confirm clip and link")
        _, n = self.checked_note("Birds", 3, 2)
        assert n["source"].count("red kite") == 1
        self.shot("linked")
        def verify_map():
            references, body, quote = self.graph_record(n["id"])
            assert references and not body and not quote, (references, body, quote)
        verify_map()
        self.choose_passage("Clip and link", "Daisies")
        self.wait("Confirm clip and link")
        competing = self.book_record(change=True)
        self.hit("Confirm clip and link")
        self.wait("New note")
        assert self.book_record() == competing, "overwrote another writer"
        self.shot("stale")
        self.send("Page.reload")
        self.settle(1)
        self.ready()
        self.hit("Panes")
        self.hit("Open Knot notebook")
        self.wait("Birds · pinned")
        self.wait("Other")
        assert self.book_record() == competing
        self.shot("reopened")
        self.assert_linked()
        verify_map()
        self.hit("Other")
        self.hit("Edit note")
        self.fill("Note text", "Revised body")
        self.hit("Save note")
        self.wait("New note")
        edited = self.book_record()
        def other_note(book):
            return next(n for n in book["notes"] if n["title"] == "Other")
        assert other_note(edited)["source"] == "Revised body"
        assert other_note(edited)["passages"] == other_note(competing)["passages"]
        assert edited["pin"] == first["pin"]
        print("Editing prose preserved the fixed quotation ledger")
        print("Confirmed restart and stale write refusal")

    def zoom_pixels(self, name):
        from PIL import Image
        self.shot(name)
        with Image.open(self.out / (name + ".png")) as img:
            return img.crop((80, 80, 810, 605)).convert("RGB").tobytes()

    def check_zoom(self):
        shell = self.point("Map")
        once = self.zoom_pixels("read")
        self.hit("Open page zoom")
        self.wait("Increase page zoom")
        # Aim at 100%, drag to 200% and compare the actual Read pixels.
        def drag(cancel):
            def pointer(kind, x, y):
                self.send("Input.dispatchMouseEvent", type=kind, x=x, y=y,
                          button="left", buttons=0 if kind=="mouseReleased" else 1, clickCount=1)
            pointer("mousePressed", 955, 73)
            pointer("mouseMoved", 1006, 97)
            self.settle()
            assert self.zoom_pixels("preview") == once
            if cancel:
                self.key("Escape", "Escape", 27)
            pointer("mouseReleased", 1006, 97)
            self.settle()
        drag(True)
        assert self.zoom_pixels("cancelled") == once
        if not self.matches("Close zoom dial"):
            self.hit("Open page zoom")
        drag(False)
        twice = self.zoom_pixels("applied")
        assert twice != once and shell == self.point("Map")
        self.hit("Reset page zoom")
        assert self.zoom_pixels("reset") == once
        self.hit("Increase page zoom")
        small = self.zoom_pixels("increased")
        assert small != once and small != twice
        self.hit("Decrease page zoom")
        assert self.zoom_pixels("decreased") == once
        self.key("=", "Equal", 187, 2)
        assert self.zoom_pixels("shortcut") == small
        self.key("0", "Digit0", 48, 2)
        assert self.zoom_pixels("normal") == once
        self.hit("Close zoom dial")
        print("Zoom preview, escape, release, buttons and shortcuts verified")

    def open_markdown(self, url, out):
        self.out = out
        self.size(1360, 950, 1)
        self.send("Page.navigate", url=url)
        self.ready()
        self.pick_file()
        self.hit("Panes")
        self.hit("Document tools")
        self.hit("Panes")
        self.hit("Read selected")
        self.wait("Open page zoom")
        self.settle()

    def break_save(self, graph):
        # Inject a transaction abort at the real storage boundary in this
        # disposable origin. Let the notebook commit first for the Map case.
        self.evaluate("""(graph=>{
          const proto=IDBObjectStore.prototype, put=proto.put;
          let started=false;
          window.rejected=false;
          proto.put=function(...args){
            const req=put.apply(this,args);
            const notebook=String(args[1]).includes("turnstone/knot/");
            if(notebook) started=true;
            if(started && notebook!==graph && this.name==="muniment"){
              proto.put=put;
              window.rejected=true;
              this.transaction.abort();
            }
            return req;
          };
          return true;
        })(""" + json.dumps(graph) + ")")

    def reading_failures(self, url, out):
        self.open_markdown(url, out)
        self.hit("Knot notebook")
        self.choose_passage("Clip to notebook", "Daisies")
        self.fill("Note title", "Lab")
        self.hit("Use new note")
        self.hit("Confirm clip")
        first, note = self.checked_note("Lab", 1, 1)
        assert first["pin"] == note["id"]
        self.choose_passage("Clip to notebook", "red kite")
        self.wait("Confirm clip")
        self.hit("Map")
        self.hit("Confirm clip")
        self.wait("New note")
        assert self.book_record() == first, "confirmed a retired Read"
        self.shot("changed-source")
        self.hit("Close notebook")
        self.hit("Read")
        self.wait("Open page zoom")
        self.hit("Knot notebook")
        self.choose_passage("Clip and link", "Field notes")
        self.wait("Confirm clip and link")
        self.break_save(False)
        self.hit("Confirm clip and link")
        self.wait("New note")
        assert self.evaluate("window.rejected")
        assert self.book_record() == first
        self.shot("write-failed")
        assert self.graph_record(note["id"])[0] == 0
        self.choose_passage("Clip and link", "red kite")
        self.wait("Confirm clip and link")
        self.break_save(True)
        self.hit("Confirm clip and link")
        saved, note = self.checked_note("Lab", 2, 2, after="Retry Map save")
        assert self.evaluate("window.rejected")
        assert note["source"].count("red kite") == 1
        self.shot("map-failed")
        self.hit("Retry Map save")
        self.wait("New note")
        self.shot("map-retried")
        self.assert_linked()
        assert self.book_record() == saved
        assert self.graph_record(note["id"])[0] > 0
        print("Failed note and failed link with Map-only retry verified")
        self.send("Page.enable")
        self.send("Page.addScriptToEvaluateOnNewDocument",
                  source="window.graphshellViewRole='follower'")
        self.send("Page.reload")
        self.settle(1)
        self.ready()
        self.hit("Panes")
        self.hit("Open Knot notebook")
        assert self.evaluate("window.graphshellViewRole === 'follower'")
        self.wait("Lab · pinned")
        for action in ("Edit note", "New note", "Clip to notebook", "Clip and link"):
            assert not self.matches(action), action
        self.shot("read-only")
        self.assert_linked()
        assert self.book_record() == saved
        print("Read-only follower verified")

    def reading(self, url, out):
        self.open_markdown(url, out)
        self.check_zoom()
        self.check_save()
        assert not any("could not draw" in e or "exceptionThrown" in e for e in self.events)

    def stored_zooms(self):
        return self.evaluate("""(async()=>{
          const request = r=>new Promise((ok,fail)=>{
            r.onsuccess=()=>ok(r.result); r.onerror=()=>fail(r.error);
          });
          const db=await request(indexedDB.open("turnstone-local-v1"));
          const store=db.transaction("muniment").objectStore("muniment");
          const [keys, values]=await Promise.all([request(store.getAllKeys()),request(store.getAll())]);
          db.close();
          const result=[];
          for(const [i,k] of keys.entries()){
            if(!String(k).includes("forme-workspace")) continue;
            const model=JSON.parse(new TextDecoder().decode(values[i]));
            if(model.page_zooms) result.push(model.page_zooms);
          }
          return result;
        })()""")

    def await_percent(self, expected):
        for _ in range(40):
            records = self.stored_zooms()
            if records and any(any(r[1] == expected for r in record.values()) for record in records):
                return records
            time.sleep(0.2)
        raise AssertionError((expected, records))

    def scripted_button(self, name, grant, source):
        self.hit("Settings")
        self.hit("Customize")
        self.hit("New button")
        self.fill("Label", name)
        self.hit("New script")
        self.fill("Script name", name + " action")
        self.fill("Lua source", source)
        self.fill("Allowed command IDs (space separated)", grant)
        self.hit("Apply")
        self.wait("New button")
        self.hit("Done")
        self.hit("Read")
        self.wait("Open page zoom")

    def direct_clip(self):
        self.scripted_button("Save passage","knot:clip-to-notebook",'command("knot:clip-to-notebook", "")')
        self.hit("Knot notebook")
        self.hit("New note")
        self.fill("Note title", "Field")
        self.fill("Note text", "Birds")
        self.hit("Save and pin")
        first,_ = self.checked_note("Field",1,0)
        self.choose_passage("Select passage","red kite")
        self.wait("Clear passage")
        self.shot("selected")
        self.hit("Save passage")
        self.wait("Confirm clip")
        assert self.book_record()==first
        self.hit("Cancel")
        self.choose_passage("Select passage","red kite")
        self.wait("Clip to notebook")
        self.hit("Clip to notebook")
        saved,n = self.checked_note("Field",2,1)
        assert saved["pin"] == first["pin"] and n["source"].count("red kite")==1
        self.shot("direct")
        print("Exact pinned save once and script review verified")

    def parity(self, url, out, mode):
        if mode == "files":
            return self.file_checks(url,out)
        if mode == "settings":
            self.out = out
            self.size(1400, 1300, 1)
            self.send("Page.navigate", url=url)
            self.ready()
            self.hit("Settings")
            self.fill("Search settings", "proxy")
            self.shot("explanation")
            assert self.evaluate("""[...document.querySelectorAll('[data-cambium-mirror] *')]
              .some(n=>n.textContent.includes('Desktop only: Network'))""")
            self.fill("Search settings", "Mod projects")
            self.hit("New Lua command")
            self.fill("Script name", "Framing")
            self.fill("Lua source", 'command("view:fit", "")')
            self.fill("Allowed command IDs (space separated)", "view:fit")
            self.hit("Save command only")
            self.wait("New button")
            self.hit("Done")
            saved = self.record()
            assert not saved["layout"]["toolbar"]
            self.fill("Search settings", "Command packs")
            self.wait("Revoke grants for Framing")
            self.shot("grants")
            self.hit("Revoke grants for Framing")
            self.wait("Revoke grants for Framing", False)
            assert list(self.record()["scripts"].values())[0]["grants"] == ""
            print("Independent script creation, search and grant revocation passed")
            return
        self.open_markdown(url, out)
        if mode == "direct":
            return self.direct_clip()
        if mode == "typed":
            self.scripted_button("Large type","page:zoom-set",'command("page:zoom-set", 150)')
            self.hit("Large type")
            before = self.await_percent(150)
            self.shot("typed")
            self.scripted_button("Invalid","page:zoom-set",'command("page:zoom-set", 200); command("page:zoom-set", 149)')
            self.hit("Invalid")
            self.settle(1)
            assert self.stored_zooms() == before
            print("Typed page zoom and all-batch rejection verified")
            return
        self.hit("Open page zoom")
        if mode == "target":
            self.hit("Increase page zoom")
            before = self.await_percent(110)
            self.hit("Close zoom dial")
            self.hit("Panes")
            self.hit("Duplicate view")
            self.settle(1)
            self.hit("Arrange")
            self.hit("Arrange side by side")
            self.settle(1)
            self.hit("Read")
            self.settle(1)
            assert len(self.matches("Open page zoom")) == 2, self.nodes()
            self.shot("two-readers")
            self.size(1540, 1500, 1)
            self.hit("Settings")
            self.hit("Customize")
            self.hit("New button")
            self.fill("Label", "First view")
            self.fill("Click", "page:zoom-in")
            self.hit("Pin this subject", 0 if len(self.matches("Pin this subject")) == 3 else 1)
            self.hit("Apply")
            self.hit("New button")
            self.fill("Label", "Clip first")
            self.fill("Click", "knot:choose-clip-destination")
            self.hit("Pin this subject", 0 if len(self.matches("Pin this subject")) == 3 else 1)
            self.hit("Apply")
            self.wait("New button")
            self.hit("Done")
            self.hit("Read")
            self.settle(1)
            pin = next(n[0] for n in self.nodes() if n[0].startswith("First view · pin"))
            self.hit(pin)
            after = self.await_percent(125)
            assert len(after) == 1 and len(after[0]) == 2
            access, (document, _) = next(iter(before[0].items()))
            assert after[0][access] == [document, 125]
            assert sorted(after[0].values()) == [[document, 110], [document, 125]]
            self.shot("targeted")
            clip = next(n[0] for n in self.nodes() if n[0].startswith("Clip first · pin"))
            assert pin.split(" · pin")[-1] == clip.split(" · pin")[-1]
            self.choose_passage(clip, "red kite")
            self.fill("Note title", "From first")
            self.hit("Use new note")
            self.hit("Confirm clip")
            _, note = self.checked_note("From first", 1, 1)
            assert note["source"].count("red kite") == 1
            self.shot("targeted-clip")
            print("Independent showing zoom and targeted notebook write passed")
            return
        if mode == "blocked":
            self.evaluate("window.open=()=>{window.wasBlocked=true;return null};true")
        elif mode == "window":
            self.evaluate("""(() => {
              const open = window.open.bind(window);
              window.open = (...args) => {
                window.testPane = open(...args);
                return window.testPane;
              };
            })()""")
        self.hit("Dock beside" if mode == "dock" else "Dial in new window")
        self.wait("Close zoom dial", False)
        if mode == "window":
            from urllib.request import urlopen
            from websockets.sync.client import connect
            for _ in range(135):
                pages = self.send("Target.getTargets")["targetInfos"]
                popup = next((p for p in pages if "turnstone-pane.html" in p["url"]), None)
                if popup and self.evaluate("""Array.from(window.testPane.document.querySelectorAll(
                  '#pane-controls [role=button]')).some(n=>(n.ariaLabel||n.textContent)==='Increase page zoom')"""):
                    break
                if self.evaluate("window.testPane === null || window.testPane?.closed"):
                    break
                time.sleep(.3)
            assert popup and not self.evaluate("window.testPane.closed"), self.events
            with urlopen(f"http://127.0.0.1:{self.debug_port}/json/list") as response:
                target = next(t for t in json.load(response) if t["id"] == popup["targetId"])
            with connect(target["webSocketDebuggerUrl"], max_size=16 << 20, proxy=None) as socket:
                pane = type(self)(socket)
                pane.out = self.out
                assert pane.evaluate("""Array.from(document.querySelectorAll('#pane-controls [role=button]'))
                    .some(n=>(n.ariaLabel||n.textContent)==="Increase page zoom")""")
                # The presentation is a canvas with a separate accessibility
                # mirror. Use an actual pointer on the rendered + control.
                top = pane.evaluate("document.getElementById('surface').getBoundingClientRect().top")
                pane.click(350, top + 65)
                self.await_percent(110)
                pane.settle(1)
                pane.shot("secondary")
            self.send("Target.closeTarget", targetId=popup["targetId"])
        elif mode == "blocked":
            assert self.evaluate("window.wasBlocked===true")
        self.wait("Increase page zoom")
        self.wait("Open page zoom")
        if mode != "window":
            self.hit("Increase page zoom")
        before = self.await_percent(110)
        self.shot(mode)
        self.hit("Reset page zoom")
        self.settle(1)
        assert not self.stored_zooms()
        self.hit("Increase page zoom")
        assert self.await_percent(110) == before
        self.settle(1)
        self.send("Page.reload")
        self.ready()
        assert self.await_percent(110) == before
        # A picked document's bytes are deliberately private to the old tab.
        self.wait("Increase page zoom", False)
        self.shot("restored")
        print("Independent placement, live scale, reset, reload and private source guard passed", mode)
