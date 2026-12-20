import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
import "./capture-model.js";

const listeners = [];
const stored = {};
const chrome = {
  action: { onClicked: { addListener() {} } },
  tabs: { create: async () => {} },
  runtime: {
    id: "graphshell",
    getURL: (path) => `chrome-extension://graphshell/${path}`,
    onMessage: { addListener: (listener) => listeners.push(listener) },
    sendMessage: (message) => new Promise((resolve) => listeners[0](message,
      { id: "graphshell", url: "chrome-extension://graphshell/graph.html" }, resolve)),
  },
  storage: { local: {
    async get(keys) { return Object.fromEntries(keys.filter((key) => key in stored).map((key) => [key, stored[key]])); },
    async set(values) { Object.assign(stored, values); },
  } },
  permissions: { contains: async () => true, onAdded: { addListener() {} }, onRemoved: { addListener() {} } },
  history: {},
};
const context = vm.createContext({ chrome, console, URL, crypto: { randomUUID: () => "ack-scope" } });
context.globalThis = context;
for (const file of ["capture-model.js", "background.js"]) {
  vm.runInContext(fs.readFileSync(new URL(`./${file}`, import.meta.url), "utf8"), context);
}

const root = { dataset: {} };
const status = { textContent: "", dataset: {} };
const documentListeners = new Map();
globalThis.chrome = chrome;
globalThis.location = { search: "" };
const batches = [];
globalThis.document = {
  dispatchEvent: (event) => {
    assert.equal(event.type, "graphshell-capture-batch");
    batches.push(JSON.parse(event.detail));
    return true;
  },
  querySelector: (selector) => selector === "#capture-status" ? status
    : selector === "graphshell-view, graphshell-tree" ? root : null,
  addEventListener: (name, listener, options) => documentListeners.set(name, { listener, once: options?.once }),
  dispatch(name) {
    const entry = documentListeners.get(name);
    if (entry?.once) documentListeners.delete(name);
    return entry?.listener();
  },
};
const settle = async () => { for (let turn = 0; turn < 20; turn++) await new Promise(setImmediate); };
const send = (message) => chrome.runtime.sendMessage(message);

const visit = (id, at) => ({
  source: "firefox", visit_id: id, source_scope: { product: "firefox", profile: "p", generation: "g" },
  parent: { kind: "unknown" }, original_unix_micros: at * 1000, source_is_local: null,
  url: `https://example.net/${id}`, title: null, favicon_url: null, referrer_url: null,
  transition: "link", at_ms: at, private: false,
});
stored["graphshell.capture.policy.v1"] = { ...globalThis.GraphshellCaptureModel.defaultPolicy(), enabled: true };
stored["graphshell.capture.queue.v1"] = [visit("one", 1), visit("two", 2)];

const { prepareCapture } = await import("../extension-profile.js");
await prepareCapture();
assert.equal(JSON.parse(globalThis.graphshellInitialVisitsJson).length, 2, "the page is handed the queue");

await settle();
assert.equal((await send({ type: "capture.pull" })).visits.length, 2, "the queue waits for the host");

Object.assign(root.dataset, { captureAccepted: "1", captureDropped: "0", captureBuffered: "1" });
await globalThis.document.dispatch("graphshell-capture-complete");
await settle();
assert.equal((await send({ type: "capture.pull" })).visits.length, 0, "the announcement drains the queue");
assert.equal(status.textContent, "Graph updated · 1 visits · 1 awaiting parents · 0 filtered",
  "the counters are read from the Graphshell root");

assert.equal(batches.length, 0, "an empty queue sends no batch");
const notice = () => listeners[1]({ type: "capture.available" }, { id: "graphshell" });
const queued = async () => (await send({ type: "capture.pull" })).visits.length;
stored["graphshell.capture.queue.v1"] = [visit("three", 3)];
notice();
await settle();
assert.deepEqual(batches.map((batch) => [batch.batch, batch.visits.length]), [[1, 1]]);
stored["graphshell.capture.queue.v1"] = [visit("three", 3), visit("four", 4)];
notice();
await settle();
assert.equal(batches.length, 1, "a notice during a batch waits for its answer");

Object.assign(root.dataset, { captureBatch: "1", captureBatchError: "store refused" });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal(await queued(), 2, "a failed batch stays queued");
assert.match(status.textContent, /not saved · store refused/);
assert.equal(batches.length, 1);

notice();
await settle();
assert.deepEqual(batches.map((batch) => [batch.batch, batch.visits.length]), [[1, 1], [2, 2]]);
Object.assign(root.dataset, { captureBatch: "1", captureBatchError: "" });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal(await queued(), 2, "a stale answer acknowledges nothing");
Object.assign(root.dataset, { captureBatch: "2", captureBatchAccepted: "2", captureBatchBuffered: "0", captureBatchDropped: "0" });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal(await queued(), 0, "a committed batch is acknowledged");
assert.match(status.textContent, /2 new visit/);
console.log("Graphshell capture acknowledgement smoke passed");
