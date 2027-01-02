import assert from "node:assert/strict";
import test from "node:test";
import { personalFiles } from "../personal-files.js";

function fixture(bytes = "first") {
  const disk = { bytes, writes: 0, aborts: 0 };
  const handle = {
    async getFile() {
      // Coarse mtime: equal timestamps and equal sizes do not prove equality.
      return new File([disk.bytes], "field.md", { lastModified: 42 });
    },
    async isSameEntry(other) { return other === this; },
    async createWritable({ mode }) {
      assert.equal(mode, "exclusive");
      let pending;
      disk.before?.();
      return {
        async abort() { disk.aborts++; },
        async write(value) {
          pending = new TextDecoder().decode(value);
          disk.during?.();
        },
        async close() { disk.writes++; disk.bytes = pending; disk.after?.(); },
      };
    },
  };
  const host = {
    showOpenFilePicker: async () => [handle],
    showSaveFilePicker: async () => handle,
  };
  const run = personalFiles(host);
  async function call(action, overrides = {}) {
    return JSON.parse(await run(JSON.stringify({
      action, id: [["workspace","persona"],"note-id"], kind: "note", source: "second",
      name: "field", ...overrides,
    })));
  }
  return { call, disk, host, handle };
}

test("draft, explicit save, refreshed baseline, scoped handle", async () => {
  const { call, disk } = fixture();
  assert.deepEqual(await call("open"), { source:"first", name:"field.md", writable:true });
  assert.equal(disk.writes, 0);
  for (const wrong of [{id: "other"}, {kind:"lua"}, {id:[["workspace","other"],"note-id"]}]) {
    await assert.rejects(call("save",wrong), /Reopen/);
  }
  await call("save");
  assert.equal(disk.bytes, "second");
  await call("save", {source:"third"});
  assert.equal(disk.bytes, "third");
  assert.equal(disk.writes, 2);
});

test("same-sized external change stops Save and Save As to same file", async () => {
  const { call, disk } = fixture();
  await call("open");
  disk.bytes = "other";
  await assert.rejects(call("save"), /changed outside/);
  await assert.rejects(call("export"), /changed outside/);
  assert.equal(disk.writes, 0);
});

for (const phase of ["before","during"]) {
  test("abort if another writer intervenes: " + phase, async () => {
    const { call, disk } = fixture();
    await call("open");
    disk[phase] = () => { disk.bytes = "other"; };
    await assert.rejects(call("save"), /changed outside/);
    assert.equal(disk.writes, 0);
    assert.equal(disk.aborts, 1);
    assert.equal(disk.bytes, "other");
  });
}
test("refuse bad input, permission denial and overlapping calls", async () => {
  for (const bad of ["a\0b", new Uint8Array([0xff]), "x".repeat(65537)]) {
    await assert.rejects(fixture(bad).call("open", {kind:"lua"}));
  }
  const { call, disk, handle } = fixture();
  await call("open");
  handle.createWritable = async () => { throw new Error("denied"); };
  const one = call("save");
  await assert.rejects(call("save"), /Finish/);
  await assert.rejects(one, /denied/);
  assert.equal(disk.writes, 0);
});

test("verify the installed bytes without automatic retry", async () => {
  const { call, disk } = fixture();
  disk.after = () => { disk.bytes = "edited"; };
  await assert.rejects(call("export"), /verified/);
  assert.equal(disk.writes, 1);
  assert.equal(disk.bytes, "edited");
});

test("fallback import and download confer no write access", async () => {
  const { call, host } = fixture();
  delete host.showOpenFilePicker;
  delete host.showSaveFilePicker;
  let download;
  host.document = { createElement(tag) {
    return tag === "input" ? {
      files:[new File(["return 1"],"test.lua")], click() {this.onchange();},
    } : {click() { download = this.download; }};
  }};
  const lua = { kind:"lua" };
  const opened = await call("open",lua);
  assert.equal(opened.source, "return 1");
  assert.equal(opened.writable, false);
  assert.equal((await call("export",lua)).download, true);
  assert.equal(download,"field.lua");
  await assert.rejects(call("save",lua), /Reopen/);
});
