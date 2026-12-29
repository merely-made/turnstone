import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const event = () => ({ listeners: [], addListener(listener) { this.listeners.push(listener); } });
const [messages, clicked, menus, installed] = [event(), event(), event(), event()];
const stored = {};
const session = {};
const area = (held) => ({
  async get(keys) { return Object.fromEntries(keys.filter((key) => key in held).map((key) => [key, held[key]])); },
  async set(values) { Object.assign(held, structuredClone(values)); },
  async remove(keys) { for (const key of keys) delete held[key]; },
});
const created = [];
const injections = [];
const badges = [];
const granted = new Set();
let result = null;
let failure = null;
let duringRead = null;
let now = 1000;
const chrome = {
  action: { onClicked: clicked, async setBadgeText(value) { badges.push(value); }, async setTitle() {} },
  contextMenus: { create: (item) => created.push(item), onClicked: menus },
  tabs: { create: async () => {}, onUpdated: event() },
  runtime: { id: "graphshell", getURL: (path) => `chrome-extension://graphshell/${path}`,
    onMessage: messages, onInstalled: installed, async sendMessage() {} },
  storage: { local: area(stored), session: area(session) },
  permissions: { contains: async ({ origins }) => (origins ?? []).every((origin) => granted.has(origin)),
    onAdded: event(), onRemoved: event() },
  scripting: { async executeScript(details) {
    injections.push(details);
    if (failure) throw new Error(failure);
    await duringRead?.();
    return [{ result }];
  } },
};
const context = vm.createContext({ chrome, console, URL, TextEncoder, structuredClone,
  Date: { now: () => (now += 1) }, crypto: { randomUUID: () => "scope" }, importScripts() {} });
context.globalThis = context;
for (const file of ["capture-model.js", "page-capture.js", "page-worker.js", "background.js"]) {
  vm.runInContext(fs.readFileSync(new URL(`./${file}`, import.meta.url), "utf8"), context);
}
// Exercise the function injected into a page, rather than just its queue.
{
  const { snapshotDocument, LIMITS } = context.GraphshellPageCapture;
  context.Node = { ELEMENT_NODE: 1, TEXT_NODE: 3 };
  const element = (localName, attrs, children = []) => ({
    localName, nodeType: 1, getAttribute: (key) => attrs[key] ?? null,
    closest: () => attrs.hidden ?? null,
    lastChild: children.reduce((previousSibling, node) => ({ ...node, previousSibling }), null),
  });
  context.location = { href: "https://garden.example/notes" };
  context.document = {
    contentType: "text/html", baseURI: context.location.href,
    documentElement: element("html", { prefix: "ex: https://garden.example/ns/", lang: "en" }),
    head: { querySelectorAll: () => [
      element("meta", { property: "ex:name", content: 'Garden & "pond"' }),
      element("meta", { property: "ex:private", content: "secret", hidden: true }),
      element("meta", { property: "ex:note", content: "see (https://private.example/s)" }),
      element("link", { property: "ex:link", href: "https://private.example/links" }),
    ] },
    body: element("body", { about: "/garden" }, [
      element("article", { itemscope: "", itemtype: "https://schema.org/Place", itemid: "/place" }, [
        element("data", { itemprop: "name", value: "Rose  garden", onclick: "secret" }),
        element("a", { property: "ex:page", href: "/page?secret#top" }),
        element("input", { itemprop: "name", value: "secret" }),
      ]),
    ]),
  };
  const { html, coverage } = snapshotDocument({
    limits: LIMITS, excluded_origins: ["https://private.example"], strip_query: true,
  });
  assert.match(html, /prefix="ex: https:\/\/garden.example\/ns\/"/);
  assert.match(html, /about="\/garden"/);
  assert.match(html, /content="Garden &amp; &quot;pond&quot;"/);
  assert.match(html, /itemscope="" itemtype="https:\/\/schema.org\/Place" itemid="\/place"/);
  assert.match(html, /itemprop="name" value="Rose  garden"/);
  assert.match(html, /href="\/page#top"/);
  assert.doesNotMatch(html, /secret|private|onclick/);
  assert.equal(coverage.fields, 1);
  assert.equal(coverage.hidden, 1);
  assert.equal(coverage.withheld_links, 2);
}
const PAGE = { id: "graphshell", url: "chrome-extension://graphshell/graph.html" };
const send = (message) => new Promise((resolve) => messages.listeners[0](message, PAGE, resolve))
  .then((answer) => { if (answer?.error) throw new Error(answer.error); return answer; });
const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const read = (url, html = "<body><a href=\"/b\">b</a></body>", extra = {}) =>
  ({ url, base: url, title: "Garden", html, coverage: { frames: 2, hidden: -1, truncated: false }, ...extra });
async function menu(tab, value) {
  result = value;
  menus.listeners[0]({ menuItemId: "graphshell.page.capture" }, { id: 1, windowId: 1, incognito: false, ...tab });
  await settle();
  return send({ type: "page.status" });
}

installed.listeners[0]();
assert.deepEqual([...created[0].contexts], ["page", "action"]);
await assert.rejects(send({ type: "page.capture" }), /Click the Turnstone Companion button/);

const url = "https://garden.example/notes";
let status = await menu({ url: `${url}#top` }, read(`${url}#top`));
assert.equal(status.queued, 1, JSON.stringify(status));
assert.equal(status.state.last.ok, true);
assert.equal(injections[0].target.tabId, 1);
let pulled = await send({ type: "page.pull" });
assert.equal(pulled.pages[0].url, url);
assert.equal(pulled.pages[0].coverage.frames, 2);
assert.equal(pulled.pages[0].coverage.hidden, 0, "a nonsense count is not carried");
status = await menu({ url }, read(url, "<body>again</body>"));
assert.equal(status.queued, 1, "a page kept twice waits once");
await send({ type: "page.ack", keys: pulled.keys, kept: 1 });
assert.equal((await send({ type: "page.status" })).queued, 1, "the newer read is not acknowledged by the older key");
pulled = await send({ type: "page.pull" });
await send({ type: "page.ack", keys: pulled.keys, kept: 1 });
assert.equal((await send({ type: "page.status" })).queued, 0);

const count = injections.length;
status = await menu({ url, incognito: true }, read(url));
assert.match(status.state.last.message, /Private/);
status = await menu({ url: "chrome://settings" }, read(url));
assert.equal(injections.length, count, "refused pages are not read");
status = await menu({ url }, read("https://garden.example/other"));
assert.match(status.state.last.message, /changed/);
status = await menu({ url }, { refused: "not_html" });
assert.match(status.state.last.message, /not an HTML page/);
failure = "Cannot access contents of the page.";
status = await menu({ url }, null);
assert.match(status.state.last.message, /refused to read/);
failure = null;
assert.equal(status.queued, 0);
assert.equal(badges.at(-1).text, "!");

assert.deepEqual([...created[1].contexts], ["selection"]);
async function pick(tab, value, info = {}) {
  result = value;
  menus.listeners[0]({ menuItemId: created[1].id, ...info },
    { id: 1, windowId: 1, incognito: false, url, title: "Garden", ...tab });
  await settle();
  return send({ type: "page.status" });
}
const refused = status.state.refused;
status = await pick({ url: `${url}#top` }, "Mind the bins.\n\nTurn them.");
assert.equal(status.words.text, "Mind the bins.\n\nTurn them.");
assert.equal(status.words.url, url);
assert.deepEqual([...injections.at(-1).target.frameIds], [0]);
await send({ type: "page.words.drop", id: "another" });
assert.ok((await send({ type: "page.status" })).words, "only the words that were signed are dropped");
await send({ type: "page.words.drop", id: status.words.id });
assert.equal((await send({ type: "page.status" })).words, null);
for (const [tab, value, expected] of [
  [{ incognito: true }, "Private", /Private/], [{}, "  ", /No words/], [{}, "a".repeat(100_001), /too much text/],
]) {
  status = await pick(tab, value);
  assert.match(status.state.last.message, expected);
  assert.equal(status.words, null);
}
assert.equal(status.state.refused, refused, "words are not counted as pages");
failure = "Cannot access contents of the frame.";
status = await pick({}, null, { frameId: 3, frameUrl: "https://inner.example/a", selectionText: "Inner words" });
failure = null;
assert.equal(status.words.url, "https://inner.example/a");
assert.equal(status.words.text, "Inner words");
await send({ type: "page.words.drop", id: status.words.id });

clicked.listeners[0]({ id: 5, url, title: "Garden", incognito: false });
await settle();
result = read(url);
assert.equal((await send({ type: "page.status" })).source.title, "Garden");
await send({ type: "page.capture" });
assert.equal(injections.at(-1).target.tabId, 5);
clicked.listeners[0]({ id: 6, url, title: "Private", incognito: true });
await settle();
assert.equal((await send({ type: "page.status" })).source, null, "a private tab is not remembered");

await send({ type: "capture.configure", policy: { strip_query: false } });
assert.equal((await send({ type: "page.status" })).queued, 1, "an unchanged policy keeps the queue");
await send({ type: "capture.configure", policy: { excluded_origins: ["https://private.example"] } });
status = await send({ type: "page.status" });
assert.equal(status.queued, 0, "a stricter policy discards what was read under the older one");
assert.equal(status.state.discarded, 1);
duringRead = () => send({ type: "capture.configure", policy: { excluded_origins: ["https://garden.example"] } });
status = await menu({ url }, read(url));
duringRead = null;
assert.equal(status.queued, 0, "an exclusion saved during the read wins");
await send({ type: "capture.configure", policy: {} });

const site = "https://garden.example";
const watching = (sender) => new Promise((resolve) => messages.listeners[0]({ type: "page.changed" }, sender, resolve));
const loaded = async (tab) => {
  chrome.tabs.onUpdated.listeners.forEach((listener) => listener(tab.id, { status: "complete" }, tab));
  await settle();
};
const tab = { id: 7, url: `${site}/followed`, title: "Garden", incognito: false };
result = read(tab.url);
await assert.rejects(send({ type: "page.follow", site }), /not granted access/);
granted.add(`${site}/*`);
await assert.rejects(send({ type: "page.follow", site: `${site}/followed` }), /not a web page/);
let reads = injections.length;
await loaded(tab);
assert.equal(injections.length, reads, "access alone reads nothing");
assert.deepEqual((await send({ type: "page.follow", site })).sites, [site]);
reads = injections.length;
await loaded(tab);
assert.equal(injections.length, reads + 2, "the page is read, then watched");
assert.equal(injections.at(-1).target.tabId, 7);
assert.equal((await send({ type: "page.status" })).queued, 1);
await loaded({ ...tab, incognito: true });
await loaded({ ...tab, url: "https://elsewhere.example/" });
assert.equal(injections.length, reads + 2, "private windows and other sites are not read");
const from = { id: "graphshell", tab, frameId: 0, url: tab.url };
assert.equal((await watching(from)).watching, true);
assert.equal(injections.length, reads + 4, "a changed page is read again");
assert.ok((await watching({ ...from, frameId: 3 })).error, "a frame cannot ask");
assert.ok((await watching({ ...from, id: "other" })).error, "another extension cannot ask");
await send({ type: "capture.configure", policy: { excluded_origins: [site] } });
assert.equal((await watching(from)).watching, false, "an excluded site stops being read");
await send({ type: "capture.configure", policy: {} });
granted.clear();
chrome.permissions.onRemoved.listeners.forEach((listener) => listener({ origins: [`${site}/*`] }));
await settle();
assert.deepEqual((await send({ type: "page.status" })).sites, [], "removing the browser's access stops following");
assert.equal((await watching(from)).watching, false);
granted.add(`${site}/*`);
await send({ type: "page.follow", site });
await send({ type: "page.follow", site: `${site}:8443` });
assert.equal((await send({ type: "page.unfollow", site: `${site}:8443` })).unused, null, "a site still followed keeps its access");
assert.equal(JSON.stringify(await send({ type: "page.unfollow", site })),
  JSON.stringify({ sites: [], unused: { origins: [`${site}/*`] } }));
reads = injections.length;
await loaded(tab);
assert.equal(injections.length, reads);
pulled = await send({ type: "page.pull" });
await send({ type: "page.ack", keys: pulled.keys, kept: 1 });

for (let index = 0; index < 9; index += 1) {
  const address = `https://garden.example/${index}`;
  status = await menu({ url: address }, read(address));
}
assert.equal(status.queued, 8);
assert.match(status.state.last.message, /Too many pages/);

stored["graphshell.keep.policy.v1"] = { enabled: true, max_bytes: 4096 };
stored["graphshell.keep.queue.v1"] = ["garden", "private"].map((name) => (
  { url: `https://${name}.example/a`, text: "body", truncated: false, at_ms: 5, private: false }));
stored["graphshell.capture.queue.v1"] = [{ source: "chromium", visit_id: "1", url: "https://private.example/a",
  transition: "link", at_ms: 5, private: false }];
await send({ type: "capture.configure", policy: { excluded_origins: ["https://private.example"] } });
assert.deepEqual(stored["graphshell.keep.queue.v1"].map((page) => page.url), ["https://garden.example/a"]);
assert.equal(stored["graphshell.capture.queue.v1"].length, 0, "queued visits obey a later exclusion");
console.log("Graphshell page capture smoke passed");
