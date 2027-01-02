"""Drive note and command file exchange in the packaged browser."""
import json


class FileControls:
    def file_checks(self, url, out):
        self.open_markdown(url, out)
        def expect_status(message):
            assert self.evaluate("""(message => new Promise(resolve=>{
                const observer = new MutationObserver(check);
                function finish(found) { observer.disconnect(); clearTimeout(timer); resolve(found); }
                function check() {
                  if ([...document.querySelectorAll('[data-cambium-mirror]')]
                      .some(n=>n.textContent.includes(message))) finish(true);
                }
                const timer = setTimeout(()=>finish(false), 75000);
                observer.observe(document.body,{childList:true,characterData:true,subtree:true});
                check();
            }))(""" + json.dumps(message) + ")"), (message, self.events[-2:])

        # Only replace the OS picker. Real Chrome handles, writers, reads,
        # file snapshots and IndexedDB commits in a disposable origin.
        self.evaluate("""(async()=>{
          const root = await navigator.storage.getDirectory();
          window.localFile = async (name, value) => {
            const h = await root.getFileHandle(name, {create:true});
            if (value != null) {
              const w = await h.createWritable(); await w.write(value); await w.close();
            }
            return h;
          };
          window.fileText = async name => (await (await localFile(name)).getFile()).text();
          window.showOpenFilePicker = async ({types}) => [types[0].description.includes("Lua")
              ? await localFile("Example.lua", 'command("view:fit", "")')
              : await localFile("Birds.md", "Pipits")];
          window.showSaveFilePicker = async () => await localFile("Export.md","");
          return true;
        })()""")
        self.hit("Knot notebook")
        self.hit("Open note file")
        self.wait("Note text")
        assert self.matches("Note text")[0][-1] == "Pipits"
        self.fill("Note text","Gulls")
        self.hit("Save note")
        first, note = self.checked_note("Birds", 1, 0)
        assert note["source"] == "Gulls"
        assert self.evaluate("fileText('Birds.md')") == "Pipits"
        self.hit("Save back to Birds.md")
        expect_status("Saved and checked Birds.md")
        assert self.evaluate("fileText('Birds.md')") == "Gulls"
        self.evaluate("localFile('Birds.md','Swans').then(()=>true)")
        self.hit("Save back to Birds.md")
        expect_status("File changed outside Turnstone")
        assert self.evaluate("fileText('Birds.md')") == "Swans"
        assert self.book_record() == first
        self.shot("conflict")
        self.hit("Export Markdown")
        expect_status("Saved and checked Export.md")
        assert self.evaluate("fileText('Export.md')") == "Gulls"
        self.hit("Close notebook")
        self.hit("Settings")
        self.fill("Search settings","Mod projects")
        self.hit("Open Lua file")
        self.wait("Lua source")
        assert self.matches("Lua source")[0][-1] == 'command("view:fit", "")'
        assert self.matches("Allowed command IDs (space separated)")[0][-1] == ""
        self.fill("Lua source", "return 12")
        self.hit("Save command only")
        self.wait("New button")
        self.hit("Done")
        self.wait("Save back to Example.lua")
        assert self.evaluate("fileText('Example.lua')") == 'command("view:fit", "")'
        self.hit("Save back to Example.lua")
        expect_status("Saved and checked Example.lua")
        assert self.evaluate("fileText('Example.lua')") == "return 12"
        self.shot("lua")
        print("Local drafts, explicit file saves, conflict refusal and export verified")
