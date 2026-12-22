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
const context = vm.createContext({ chrome, console, URL, TextEncoder, crypto: { randomUUID: () => "ack-scope" } });
context.globalThis = context;
for (const file of ["capture-model.js", "page-capture.js", "page-worker.js", "background.js"]) {
  vm.runInContext(fs.readFileSync(new URL(`./${file}`, import.meta.url), "utf8"), context);
}

const root = { dataset: {} };
const status = { textContent: "", dataset: {} };
const documentListeners = new Map();
globalThis.chrome = chrome;
globalThis.location = { search: "" };
globalThis.sessionStorage ??= { getItem: () => null, setItem() {}, removeItem() {} };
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

const kept = (name, at) => ({ url: `https://example.net/${name}`, base: `https://example.net/${name}`, title: name,
  html: `<body>${name}</body>`, coverage: { truncated: false }, private: false, at_ms: at });
const waiting = async () => (await send({ type: "page.status" })).queued;
stored["graphshell.capture.policy.v1"].enabled = false;
stored["graphshell.page.queue.v1"] = [kept("a", 1), kept("b", 2)];
notice();
await settle();
assert.deepEqual([batches.length, batches[2].pages.length, batches[2].visits.length], [3, 2, 0],
  "a kept page is delivered while remembering visits is off");
Object.assign(root.dataset, { captureBatch: "3", captureBatchError: "store refused" });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal(await waiting(), 2, "a failed batch keeps its pages");
notice();
await settle();
Object.assign(root.dataset, { captureBatch: "4", captureBatchError: "", pageBatchKept: "2", pageBatchUnchanged: "0",
  pageBatchRefused: "0" });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal(await waiting(), 0, "committed pages are acknowledged");
assert.equal((await send({ type: "page.status" })).state.kept, 2);
const full = Array.from({ length: globalThis.GraphshellCaptureModel.DEFAULT_QUEUE_LIMIT }, (_, at) => visit(`full-${at}`, 1000 + at));
stored["graphshell.capture.queue.v1"] = full;
stored["graphshell.capture.policy.v1"].enabled = true;
notice();
await settle();
assert.equal(batches.pop().visits.length, full.length);
Object.assign(root.dataset, { captureBatch: "5", captureBatchAccepted: String(full.length) });
await globalThis.document.dispatch("graphshell-capture-batch-complete");
await settle();
assert.equal((await send({ type: "capture.pull" })).visits.length, 0, "a full queue is acknowledged");
console.log("Graphshell capture acknowledgement smoke passed");
