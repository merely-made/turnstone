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
