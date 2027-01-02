"""Use the packaged joint tool with the actual browser-local Knot owner."""
import json
import os
import time


class JointControls:
    def note_window(self, first):
        self.hit("Note text")
        if first:
            self.key("Home", "Home", 36, 2)
            self.key("End", "End", 35, 8)
        else:
            self.key("End", "End", 35, 2)
            self.key("Home", "Home", 36, 8)

    def tool(self, label, wait=False):
        # Address the real iframe rather than the retained desktop mirror.
        for _ in range(125):
            pos = self.evaluate("""(name=>{
              const f=document.querySelector('dialog iframe');
              const d=f?.contentDocument;
              if (!d) return null;
              const button=[...d.querySelectorAll('button')].find(b=>b.textContent===name && !b.disabled);
              if (!button) return null;
              const box=button.getBoundingClientRect(), origin=f.getBoundingClientRect();
              return [origin.x+box.left+box.width/2,origin.y+box.top+box.height/2];
            })(""" + json.dumps(label) + ")")
            if pos:
                if not wait:
                    self.click(*pos)
                return
            time.sleep(0.1)
        raise AssertionError((label, self.evaluate("document.querySelector('dialog iframe')?.contentDocument?.body?.innerText"), self.events))

    def reviewed_note(self, passage):
        self.note_window(True)
        self.hit("Use selection as context")
        self.hit("Review joint edit")
        assert not self.evaluate("!!document.querySelector('dialog iframe')"), "accepted overlapping selections"
        self.note_window(False)
        self.review_windows(passage)

    def review_windows(self, passage, component=None):
        self.hit("Review joint edit")
        if component:
            self.tool("Review access", wait=True)
            picker = self.send("Runtime.evaluate", expression="""document.querySelector(
                'dialog iframe').contentDocument.querySelector('input[type=file]')""")
            self.send("DOM.setFileInputFiles", files=[component], objectId=picker["result"]["objectId"])
        self.tool("Review access")
        self.tool("Allow once", wait=True)
        if component:
            identity = self.evaluate("""document.querySelector('dialog iframe')
                .contentDocument.querySelector('#identity').textContent""")
            assert os.path.basename(component) in identity, identity
            self.shot("joint-local-access")
        def material():
            return self.evaluate("""[...document.querySelector('dialog iframe')
              .contentDocument.querySelectorAll('#material pre')].map(p=>JSON.parse(p.textContent))""")
        assert material() == ["The pear tree", passage], material()
        self.tool("Allow once")
        self.tool("Apply to draft", wait=True)
        assert material() == [passage, passage.rstrip()], material()

    def joint(self, url, out):
        self.out = out
        self.size(1360, 950, 1)
        self.send("Page.navigate", url=url)
        self.ready()
        self.hit("Panes")
        self.hit("Open Knot notebook")
        self.hit("New note")
        self.fill("Note title", "Garden")
        passage = "Café and rain   "
        source = "The pear tree\nPrivate middle paragraph\n" + passage
        self.fill("Note text", source)
        self.hit("Save and pin")
        original, note = self.checked_note("Garden", 1, 0)
        assert note["source"] == source
        self.hit("Edit note")
        self.reviewed_note(passage)
        assert self.evaluate("""document.querySelector('dialog iframe')
            .contentDocument.querySelector('#offline').textContent""") == "Available offline"
        self.shot("joint-review")
        self.tool("Apply to draft")
        self.wait("Save note")
        def draft():
            return self.wait("Note text")[0][5]
        assert draft() == source.rstrip(), repr(draft())
        assert self.book_record() == original, "the tool silently saved"
        self.wait("Forget context", False)
        self.hit("Note text")
        self.key("z", "KeyZ", 90, 2)
        assert draft() == source, repr(draft())
        self.key("z", "KeyZ", 90, 10)
        assert draft() == source.rstrip(), repr(draft())
        self.shot("joint-draft")
        self.hit("Save note")
        _, saved = self.checked_note("Garden", 2, 0)
        assert saved["source"] == source.rstrip()
        self.send("Network.enable")
        self.send("Network.emulateNetworkConditions", offline=True, latency=0,
                  downloadThroughput=-1, uploadThroughput=-1)
        # An unchanged saved window can supply read-only context while this
        # same editor holds a different, unsaved note. Nothing is appended.
        self.hit("Edit note")
        self.note_window(True)
        self.hit("Use selection as context")
        self.hit("Cancel")
        self.hit("New note")
        self.fill("Note title", "Field notes")
        self.fill("Note text", passage)
        self.key("a", "KeyA", 65, 2)
        self.review_windows(passage, os.environ.get("AUTHORING_JOINT_COMPONENT"))
        self.tool("Apply to draft")
        self.wait("Save note")
        assert draft() == passage.rstrip()
        assert self.book_record()["notes"] == [saved]
        self.hit("Cancel")
        self.hit("Garden · pinned")
        self.hit("Edit note")
        self.fill("Note text", source)
        self.reviewed_note(passage)
        competing = self.book_record(change=True)
        self.tool("Apply to draft")
        self.wait("Save note")
        assert draft() == source, "changed a stale draft"
        assert self.book_record() == competing
        self.shot("joint-stale")
        assert not any("could not draw" in e or "exceptionThrown" in e for e in self.events), self.events
        print("Joint consent, one-use selection, owner validation, Undo, Redo, explicit save and competing revision passed")
