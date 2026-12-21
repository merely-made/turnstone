import { test } from "node:test";
import assert from "node:assert/strict";
import { preserveEdits } from "../pane-recovery.js";

const edit = { inputs: [{ id: 7, input: { type: "compositionend", data: "é" } }] };

test("a cancelled picker cannot release pending input", async () => {
  const host = { showSaveFilePicker: async () => { throw new DOMException("cancel", "AbortError"); } };
  await assert.rejects(preserveEdits(edit, host, assert.fail), { name: "AbortError" });
});

test("unconfirmed input is saved only after the recovery file closes", async () => {
  let stored;
  const stream = {
    async write(blob) { stored = JSON.parse(await blob.text()); },
    async close() { throw new Error("disk full"); },
    async abort() { stored = null; },
  };
  const host = { showSaveFilePicker: async () => ({ createWritable: async () => stream }) };
  await assert.rejects(preserveEdits(edit, host, assert.fail), /disk full/);
  assert.equal(stored, null);
  stream.close = async () => {};
  assert.equal(await preserveEdits(edit, host, assert.fail), true);
  assert.deepEqual(stored, edit);
});

test("a download request preserves a copy but is not a confirmed file write", async () => {
  let copy;
  assert.equal(await preserveEdits(edit, {}, blob => { copy = blob; }), false);
  assert.deepEqual(JSON.parse(await copy.text()), edit);
});
