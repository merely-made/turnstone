import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { STATE, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath) {
  console.error("usage: qualify-page-links.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR [BROWSER_BINARY]");
  process.exit(2);
}
const out = resolve(outPath);
const profile = join(out, "profile");
mkdirSync(out);

const FILLER = "<p>Compost needs air, moisture and patience.</p>".repeat(12);
const PAGES = {
  "/notes/garden": (port) => `<!doctype html><html><head><meta charset="utf-8"><title>Garden notes</title>
    <base href="/shed/"><script type="application/ld+json">{"@context":"https://schema.org",
      "@id":"/notes/garden","@type":"Article","headline":"Turning the heap","author":{"@type":"Person","name":"Ana"},
      "isBasedOn":"bins"}</script></head><body><h1>Garden notes</h1>
    <p>First, the <a href="bins#lid" rel="next">Cafe\u0301 bins</a> near the shed.</p>${FILLER}
    <p>Later, the same <a href="bins#lid">Cafe\u0301 bins</a> in winter.</p>
    <p id="changing">See <a href="worms">red wigglers</a>.</p>
    <p>Not <a href="http://localhost:${port}/private">a private page</a>.</p>
    <p hidden>HIDDENWORD <a href="hidden">hidden link</a></p>
    <form><input value="TYPEDSECRET"><textarea>TYPEDSECRET</textarea></form>
    <iframe srcdoc="<a href='/framed'>FRAMEWORD</a>"></iframe>
    <script>
      let turn = 0;
      setInterval(() => {
        turn += 1;
        const next = document.createElement("p");
        next.id = "changing";
        next.innerHTML = "Turn " + turn + ", see <a href='worms' rel='turn" + turn + "'>red wigglers " + turn + "</a>, ends " + turn + ".";
        document.querySelector("#changing").replaceWith(next);
      }, 1);
    </script></body></html>`,
  "/shed/bins": () => "<!doctype html><title>Bins</title><p>Bins</p>",
};
const requests = [];
const site = createServer((request, response) => {
  requests.push(request.url);
  const page = PAGES[request.url];
  response.writeHead(page ? 200 : 404, { "content-type": "text/html; charset=utf-8" });
  response.end(page ? page(site.address().port) : "");
});
await new Promise((done) => site.listen(0, "127.0.0.1", done));
const { port } = site.address();
const base = `http://127.0.0.1:${port}`;
const garden = `${base}/notes/garden`;
const bins = `${base}/shed/bins`;

const receipt = { browser: name, headed: true, package: resolve(packagePath), result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};

const TREE = `document.querySelector("graphshell-view, graphshell-tree")`;
const NAME = `(node) => (node.getAttribute("aria-label") || node.textContent).trim()`;
const ROWS = `[...document.querySelectorAll('[role="button"][aria-expanded]')]
  .filter((node) => /\\[[^\\]]+\\]/.test(node.textContent))
  .map((node) => ({ text: node.textContent, target: node.getAttribute("aria-description"),
    expanded: node.getAttribute("aria-expanded") }))`;
const TEXT = `${TREE}?.innerText ?? ""`;
const OBJECTS = `[...document.querySelectorAll('[role="group"][aria-label]')]
  .filter((node) => node.querySelector(':scope > [aria-description^="Drag this item"]'))
  .map((node) => { const r = node.getBoundingClientRect();
    return { name: node.getAttribute("aria-label"), x: r.x + r.width / 2, y: r.y + r.height / 2 }; })`;
const FRAME = `(() => {
  const canvas = [...document.querySelectorAll('[role="group"][aria-label]')]
    .find((node) => / shown$/.test(node.getAttribute("aria-label")));
  const dock = [...document.querySelectorAll("[data-node]")]
    .find((node) => node.textContent === "Selection, scene and presentation");
  return { canvasRight: canvas?.getBoundingClientRect().right, dockLeft: dock?.getBoundingClientRect().left };
})()`;
const PLACES = `[...document.querySelectorAll('[role="list"][aria-label^="Seen on "]')]
  .map((list) => list.querySelectorAll('[role="button"][aria-expanded]').length)`;
const press = (label) => `(() => {
  const name = ${NAME};
  const node = [...document.querySelectorAll('button, [role="button"]')].find((node) => name(node).startsWith(${JSON.stringify(label)}));
  node?.click();
  return Boolean(node);
})()`;
const STORED = `(async () => {
    const names = (await indexedDB.databases()).map((entry) => entry.name);
    let found = 0;
    for (const name of names) {
      const db = await new Promise((done, fail) => { const open = indexedDB.open(name);
        open.onsuccess = () => done(open.result); open.onerror = () => fail(open.error); });
      for (const store of db.objectStoreNames) {
        const all = await new Promise((done, fail) => { const read = db.transaction(store).objectStore(store).getAll();
          read.onsuccess = () => done(read.result); read.onerror = () => fail(read.error); });
        for (const value of all) {
          const bytes = value instanceof ArrayBuffer ? new Uint8Array(value) : value;
          const text = bytes instanceof Uint8Array ? new TextDecoder().decode(bytes) : JSON.stringify(value);
          if (text?.includes("Compost needs air")) found += 1;
        }
      }
      db.close();
    }
    const kept = JSON.stringify(await (globalThis.browser ?? globalThis.chrome).storage.local.get(null));
    return { names, found, queued: kept.includes("Compost needs air") };
  })()`;
const panel = `({ status: document.querySelector("#page-status")?.textContent ?? "",
  last: document.querySelector("#page-last")?.textContent ?? "",
  button: document.querySelector("#page-capture")?.disabled === false })`;

const shot = async (browser, page, label) => {
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(page), "base64"));
};
const ready = (browser, page) => until("the workspace", async () => {
  const state = await browser.evaluate(page, STATE);
  if (state.errors.length) throw new Error(JSON.stringify(state.errors));
  return state.role === "writer" && state.dataset.ready === "true";
}, 90_000);
const click = (browser, page, label) => until(`button ${label}`, () => browser.evaluate(page, press(label)), 30_000);

async function openPage(browser, address) {
  const page = await browser.open(address);
  await until(address, () => browser.evaluate(page,
    `document.readyState === "complete" && location.href.startsWith(${JSON.stringify(address)})`).catch(() => false));
  return page;
}

async function keep(browser, graph) {
  const page = await openPage(browser, garden);
  if (browser.pressAction) {
    await browser.activate(page);
    const opened = await browser.pressAction(garden);
    const offered = `(() => { const button = document.querySelector("#page-capture");
      return button && !button.disabled && button.textContent.includes("Garden notes") ? button : null; })()`;
    await until("the page is offered where the toolbar button leads", () => browser.evaluate(opened, `Boolean(${offered})`));
    await browser.activate(graph);
    await until("the page is offered in the open workspace", () => browser.evaluate(graph, `Boolean(${offered})`));
    await browser.activate(opened);
    await browser.evaluate(opened, `${offered}.click()`);
    receipt.waiting = await until("the page is queued", async () => {
      const now = await browser.evaluate(opened, panel);
      return now.last ? now : null;
    });
    await browser.close(opened);
    await browser.activate(graph);
  } else {
    await browser.chooseFromMenu(page, "Keep this page's links");
    await until("the page to be read before its tab closes", async () =>
      !(await browser.evaluate(graph, panel)).status.startsWith("0 pages kept · 0 waiting") || null, 30_000);
    await browser.activate(graph);
  }
  await browser.close(page);
}

async function select(browser, graph, objectName) {
  await browser.activate(graph);
  if (!(await browser.evaluate(graph, TEXT)).includes("Selection, scene and presentation")) {
    await click(browser, graph, "Inspector");
  }
  await click(browser, graph, "Fit graph");
  await sleep(2000);
  return until(`${objectName} in the inspector`, async () => {
    const object = (await browser.evaluate(graph, OBJECTS)).find((object) => object.name === objectName);
    if (!object) return false;
    await browser.mouse(graph, object.x, object.y);
    await sleep(1500);
    return (await browser.evaluate(graph, TEXT)).includes("Access inspector");
  });
}

async function rows(browser, graph) {
  await select(browser, graph, "Garden notes");
  const found = await until("kept links in the inspector", async () => {
    const found = await browser.evaluate(graph, ROWS);
    return found.length ? found : null;
  }, 30_000);
  return found.map(({ text, target }) => ({ text, target }));
}

async function typeInto(browser, graph, label, text) {
  const box = `(() => { const r = document.querySelector('[role="textbox"][aria-label="${label}"]')?.getBoundingClientRect();
    return r && { x: r.x, y: r.y, width: r.width, height: r.height, view: innerHeight }; })()`;
  const field = await until(`${label} in view`, async () => {
    const field = await browser.evaluate(graph, box);
    if (field && field.y > 120 && field.y + 120 < field.view) return field;
    if (field) await browser.mouse(graph, field.x + field.width / 2, field.view / 2, Math.max(-600, Math.min(600, field.y - field.view / 2)));
    await sleep(300);
    return null;
  });
  await browser.mouse(graph, field.x + 20, field.y + field.height / 2);
  await browser.type(graph, text);
}

let shown;
async function first(browser) {
  receipt.version = await browser.version();
  const origin = await browser.install(resolve(packagePath));
  const graph = await openPage(browser, `${origin}/graph.html`);
  shown = graph;
  await ready(browser, graph);
  await browser.evaluate(graph, `(() => {
    document.querySelector("#capture-panel").open = true;
    document.querySelector("#capture-exclusions").value = "http://localhost:${port}";
    document.querySelector("#capture-save").click();
    document.querySelector("#capture-panel").open = false;
    document.querySelector("#page-panel").open = true;
  })()`);
  await sleep(800);
  await keep(browser, graph);
  const kept = await until("the page is kept", async () => {
    const now = await browser.evaluate(graph, panel);
    return now.status.startsWith("1 page kept") ? now : null;
  });
  check(kept.status === "1 page kept · 0 waiting", "one page kept", kept);
  await shot(browser, graph, "01-kept");
  await browser.evaluate(graph, `document.querySelector("#page-panel").open = false`);
  const names = await until("three objects", async () => {
    const names = (await browser.evaluate(graph, OBJECTS)).map((object) => object.name).sort();
    return names.length === 3 ? names : null;
  });
  check(names.includes("Garden notes") && !names.some((name) => name.includes("private")),
    "the page and its two linked addresses are objects, the excluded site is not", names);

  const seen = await rows(browser, graph);
  check(seen.length === 3, "three link occurrences", seen);
  check(seen[0].target === `${bins}#lid` && seen[1].target === `${bins}#lid` && seen[0].text !== seen[1].text,
    "two links to one address keep their own context", seen.slice(0, 2));
  check(seen[0].text.includes("First, the [Cafe\u0301 bins] near the shed"), "the context is the page's own text");
  check(seen[1].text.includes("Later, the same [Cafe\u0301 bins] in winter"), "the second context is the second place");
  const turn = /Turn (\d+), see \[red wigglers (\d+)\]\s*, ends (\d+)\./.exec(seen[2].text);
  check(turn && Number(turn[1]) > 0 && turn[1] === turn[2] && turn[2] === turn[3],
    "a link on a page that keeps changing is read as one moment", seen[2]);
  const text = await browser.evaluate(graph, TEXT);
  for (const line of ["3 links to 2 addresses", "1 frame was not read.", "1 hidden part was left out.",
    "2 form fields were left out.", "1 link was withheld"]) {
    check(text.includes(line), line);
  }
  check(!/TYPEDSECRET|HIDDENWORD|FRAMEWORD/.test(text), "typed, hidden and framed text is absent");
  for (const line of ["This page", "headline: Turning the heap", `isBasedOn: ${bins}`, "author: Unnamed item 1", "name: Ana"]) {
    check(text.includes(line), `the page's data: ${line}`);
  }
  const frame = await browser.evaluate(graph, FRAME);
  check(frame.canvasRight <= frame.dockLeft, "the canvas does not cover the inspector", frame);
  await browser.evaluate(graph, press(seen[0].text));
  await until("link details", async () => (await browser.evaluate(graph, TEXT)).includes("Text range"));
  await shot(browser, graph, "02-links");
  await click(browser, graph, `Inspect links: ${bins}`);
  await until("the link's own places", async () => (await browser.evaluate(graph, TEXT)).includes("Where this link was seen"));
  const places = await browser.evaluate(graph, PLACES);
  check(places.length === 1 && places[0] === 2, "the link shows its two places", places);
  await shot(browser, graph, "03-one-link");
  return seen;
}

const POINTED = `[...document.querySelectorAll('[aria-live="polite"]')].map((node) => node.textContent)
  .find((text) => /^(Link \\d+ on |Point at a link)/.test(text)) ?? ""`;

async function point(browser, graph, seen) {
  check((await browser.evaluate(graph, POINTED)).startsWith("Point at a link"), "nothing is pointed at yet");
  const place = (index) => `(() => {
    const node = [...document.querySelectorAll('[role="button"][aria-expanded]')]
      .filter((node) => /\\[[^\\]]+\\]/.test(node.textContent))[${index}];
    const r = node.getBoundingClientRect();
    return { x: r.x + Math.min(30, r.width / 2), y: r.y + r.height / 2, view: innerHeight };
  })()`;
  const at = await until("the first link in view", async () => {
    const at = await browser.evaluate(graph, place(0));
    if (at.y > 160 && at.y + 160 < at.view) return at;
    await browser.mouse(graph, at.x, at.view / 2, Math.max(-600, Math.min(600, at.y - at.view / 2)));
    await sleep(300);
    return null;
  });
  const expect = (index) => [`Link ${index + 1} on ${garden}`, seen[index].text, seen[index].target];
  const shows = async (index) => {
    const text = await browser.evaluate(graph, POINTED);
    return expect(index).every((part) => text.includes(part)) ? text : null;
  };
  await browser.hover(graph, at.x + 5, at.y);
  await browser.hover(graph, at.x, at.y);
  receipt.hover = await until("hover shows where the first link was seen", () => shows(0));
  const moved = await browser.evaluate(graph, place(0));
  check(Math.abs(moved.y - at.y) < 1, "showing it does not move the link", { before: at.y, after: moved.y });
  await shot(browser, graph, "04-hover");
  await browser.evaluate(graph, `[...document.querySelectorAll('[role="button"][aria-expanded]')]
    .filter((node) => /\\[[^\\]]+\\]/.test(node.textContent))[0].focus()`);
  for (let step = 0; step < 6 && !(await shows(1)); step += 1) {
    await browser.tab(graph);
    await sleep(400);
  }
  receipt.focus = await shows(1);
  check(receipt.focus, "Tab shows where the second link was seen");
  check(await browser.evaluate(graph, `!${TREE}.innerText.includes("Text range")`), "neither opens the link's details");
}

async function second(browser, seen) {
  const origin = await browser.install(resolve(packagePath));
  const graph = await openPage(browser, `${origin}/graph.html`);
  shown = graph;
  await ready(browser, graph);
  const reopened = await rows(browser, graph);
  check(JSON.stringify(reopened) === JSON.stringify(seen), "the same links and contexts reopen with the site gone", reopened);
  await shot(browser, graph, "04-offline");
  await point(browser, graph, seen);

  const follower = await openPage(browser, `${origin}/graph.html`);
  await until("a second view", async () => {
    const state = await browser.evaluate(follower, STATE);
    return state.role === "follower" && state.dataset.ready === "true";
  }, 90_000);
  check((await rows(browser, follower)).length === 3, "a second view reads the kept links");
  await browser.close(follower);

  await browser.activate(graph);
  const before = await browser.evaluate(graph, STORED);
  check(before.found > 0, "the page's text is found in the browser's stores before forgetting", before);
  await click(browser, graph, "History");
  await typeInto(browser, graph, "Forget address", garden);
  const ticked = await browser.evaluate(graph, `(() => {
    const field = document.querySelector('[role="textbox"][aria-label="Forget address"]');
    const box = [...document.querySelectorAll('[role="checkbox"]')].find((node) =>
      field.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING);
    box?.click();
    return Boolean(box);
  })()`);
  check(ticked, "remove the objects too");
  await sleep(500);
  await browser.evaluate(graph, `[...document.querySelectorAll('[role="button"]')]
    .filter((node) => node.textContent.trim() === "Forget address").at(-1).click()`);
  await until("the page and its objects are forgotten", async () =>
    (await browser.evaluate(graph, OBJECTS)).length === 0);
  await sleep(3000);
  await shot(browser, graph, "05-forgotten");
  const after = await browser.evaluate(graph, STORED);
  check(after.found === 0 && !after.queued, "the page's text is gone from the browser's stores", after);
}

let browser = await launch(name, profile, binary || undefined);
try {
  const seen = await first(browser);
  await browser.quit();
  site.closeAllConnections();
  await new Promise((done) => site.close(done));
  const before = requests.length;
  browser = await launch(name, profile, binary || undefined);
  await second(browser, seen);
  check(requests.length === before, "nothing was requested from the site again");
  if (receipt.checks.every((entry) => entry.ok)) receipt.result = "pass";
} catch (error) {
  receipt.failure = String(error.stack);
  await shot(browser, shown, "failed").catch(() => {});
  console.error(receipt.failure);
} finally {
  await Promise.race([browser.quit(), sleep(15_000)]);
  browser.kill();
  site.close();
  receipt.requests = requests;
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  } catch (error) {
    console.error(`the test profile is still in use: ${error.path}`);
  }
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
