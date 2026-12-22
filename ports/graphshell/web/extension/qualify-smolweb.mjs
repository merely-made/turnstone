import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer as listenPlain } from "node:net";
import { join, resolve } from "node:path";
import { createServer } from "node:tls";
import { STATE, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, gatewayPath, binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath || !gatewayPath) {
  console.error("usage: qualify-smolweb.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR GATEWAY_BINARY [BROWSER_BINARY]");
  process.exit(2);
}
const out = resolve(outPath);
const profile = join(out, "profile");
mkdirSync(out);

const receipt = { browser: name, headed: true, result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};

const made = spawnSync("openssl", ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1",
  "-nodes", "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
  "-keyout", join(out, "site.key"), "-out", join(out, "site.crt")],
{ env: { ...process.env, MSYS_NO_PATHCONV: "1" } });
if (made.status !== 0) throw new Error(String(made.stderr));

const START = "# Moss garden\n\nQuiet stones and slow water.\n\n=> /ferns About ferns\n=> /ask Ask the gardener\n";
const PAGES = {
  "/start": `20 text/gemini\r\n${START}`,
  "/ferns": "20 text/gemini; lang=en\r\n# Fern notes\n\nFronds uncurl in spring.\n",
  "/ask": "10 Which plant?\r\n",
  "/ask?ivy": "20 text/gemini\r\n# About ivy\n\nIvy climbs the wall.\n",
  "/secret": "11 Password\r\n",
  "/members": "60 Members only\r\n",
  "/gone": "51 Not here\r\n",
  "/search?slow%20water": "20 text/gemini\r\n# Results\n\n=> /start Moss garden\n",
};
const asked = [];
const holding = new Set();
const site = createServer({ key: readFileSync(join(out, "site.key")), cert: readFileSync(join(out, "site.crt")) }, (socket) => {
  socket.on("error", () => {});
  socket.once("data", (data) => {
    const { pathname, search } = new URL(data.toString("utf8").trim());
    asked.push(pathname + search);
    if (pathname === "/slow") return holding.add(socket);
    return socket.end(PAGES[pathname + search] ?? "51 Not here\r\n");
  });
});
const listening = (server) => new Promise((done) => server.listen(0, "127.0.0.1", () => done(server.address().port)));
const base = `gemini://localhost:${await listening(site)}`;

const free = listenPlain();
const gatewayPort = await listening(free);
await new Promise((done) => free.close(done));
const settings = join(out, "gateway.toml");
writeFileSync(settings, `listen = "127.0.0.1:${gatewayPort}"\nallow_private_networks = true\n`);
const gateway = spawn(resolve(gatewayPath), [settings], { stdio: "ignore" });

const broken = listenPlain((socket) => socket.destroy());
const brokenPort = await listening(broken);
const LIST = `[[gateways]]
name = "Broken"
operator = "Nobody"
endpoint = "http://127.0.0.1:${brokenPort}"

[[gateways]]
name = "Bench"
operator = "This test"
endpoint = "http://127.0.0.1:${gatewayPort}"

[[searches]]
name = "Garden search"
operator = "This test"
address = "${base}/search"
`;

const TREE = `document.querySelector("graphshell-view, graphshell-tree")`;
const TEXT = `[document.querySelector("graphshell-view, graphshell-tree")?.innerText,
  ...[...document.querySelectorAll('[role="group"][aria-label]')].map((node) => node.getAttribute("aria-label"))].join("\\n")`;
const press = (label) => `(() => {
  const name = (node) => (node.getAttribute("aria-label") || node.textContent).trim();
  const node = [...document.querySelectorAll('button, [role="button"], a')].find((node) => [name(node), name(node).split(": ").at(-1)]
    .some((name) => name.startsWith(${JSON.stringify(label)})));
  node?.click();
  return Boolean(node);
})()`;
const FIELD = `(() => { const r = document.querySelector('[role="combobox"][aria-label="Address or graph search"]')?.getBoundingClientRect();
  return r && { x: r.x + 12, y: r.y + r.height / 2 }; })()`;
const click = (browser, page, label) => until(`button ${label}`, () => browser.evaluate(page, press(label)), 30_000);
const shows = (browser, page, text) => until(`"${text}"`, async () => (await browser.evaluate(page, TEXT)).includes(text), 45_000);
const shot = async (browser, page, label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(page), "base64"));

let shown;
async function workspace(browser) {
  const origin = await browser.install(resolve(packagePath));
  const graph = await browser.open(`${origin}/graph.html`);
  await until("the workspace", async () => {
    const state = await browser.evaluate(graph, STATE).catch(() => null);
    if (state?.errors.length) throw new Error(JSON.stringify(state.errors));
    return state?.role === "writer" && state.dataset.ready === "true";
  }, 90_000);
  await browser.activate(graph);
  shown = graph;
  return graph;
}

async function enter(browser, graph, text, choice) {
  if (!(await browser.evaluate(graph, FIELD))) await click(browser, graph, "Search document graph");
  const field = await until("the address field", () => browser.evaluate(graph, FIELD));
  await browser.mouse(graph, field.x, field.y);
  await browser.type(graph, text);
  await click(browser, graph, choice);
}

async function save(browser, graph, list) {
  await browser.evaluate(graph, `(() => {
    document.querySelector("#smolweb-panel").open = true;
    document.querySelector("#smolweb-services").value = ${JSON.stringify(list)};
    document.querySelector("#smolweb-save").click();
  })()`);
  await sleep(1000);
  const status = await browser.evaluate(graph, `document.querySelector("#smolweb-status").textContent`);
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);
  return status;
}

async function first(browser) {
  receipt.version = await browser.version();
  const graph = await workspace(browser);
  await enter(browser, graph, `${base}/start`, "Read here");
  await shows(browser, graph, "No gateway is set up");
  check(asked.length === 0, "with the bundled list nothing is asked for, and the reason is shown");
  const refused = await save(browser, graph, LIST.replace("http://127.0.0.1", "http://example.com"));
  check(refused.startsWith("Not saved"), "a gateway without https is refused", refused);
  check((await save(browser, graph, LIST)).startsWith("Saved"), "an edited list is saved");

  await enter(browser, graph, `${base}/start`, "Read here");
  await shows(browser, graph, "Quiet stones and slow water.");
  check(asked.join() === "/start", "the page is read once, past the broken gateway", asked);
  await shot(browser, graph, "01-read");

  const link = await until("the link About ferns", () => browser.evaluate(graph, `(() => {
    const r = document.querySelector('[role="group"][aria-label="About ferns"] [role="button"]')?.getBoundingClientRect();
    return r && { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`));
  await browser.mouse(graph, link.x, link.y);
  await shows(browser, graph, "Fronds uncurl in spring.");
  check(true, "a link in the page opens the next page");
  await shot(browser, graph, "02-followed");

  await enter(browser, graph, `${base}/ask`, "Read here");
  await shows(browser, graph, "Which plant?");
  await shot(browser, graph, "03-question");
  await enter(browser, graph, "ivy", "Send this answer");
  await shows(browser, graph, "Ivy climbs the wall.");
  check(asked.includes("/ask?ivy"), "a site's question is shown and answered");

  for (const [path, words] of [["/secret", "private answer"], ["/members", "personal certificate"], ["/gone", "Not here"]]) {
    await enter(browser, graph, base + path, "Read here");
    await shows(browser, graph, words);
    check(true, `${path} says why it was not shown`);
  }

  await enter(browser, graph, `${base}/slow`, "Read here");
  await until("the slow read to arrive", () => holding.size > 0);
  await click(browser, graph, "Stop");
  await shows(browser, graph, "Stopped.");
  for (const socket of holding) socket.end("20 text/gemini\r\n# Too late\n\nLATEWORD\n");
  await sleep(2500);
  check(!(await browser.evaluate(graph, TEXT)).includes("LATEWORD"), "a stopped read does not come back");

  await enter(browser, graph, "slow water", "Search Gemini with Garden search");
  await shows(browser, graph, "Results");
  check(asked.includes("/search?slow%20water"), "a search sends only the words typed", asked);
  await shot(browser, graph, "04-search");
}

async function second(browser) {
  const graph = await workspace(browser);
  const before = asked.length;
  await enter(browser, graph, "Moss", "Moss garden");
  await shows(browser, graph, "Quiet stones and slow water.");
  check(asked.length === before, "the page reopens with the site and gateway gone");
  await click(browser, graph, "Inspector");
  await shows(browser, graph, "Read through Bench, run by This test.");
  const text = await browser.evaluate(graph, TEXT);
  check(text.includes("Broken was passed over"), "the route names the gateway used and the one passed over");
  check(text.includes("This browser did not check it."), "the gateway's certificate is not called proof");
  await shot(browser, graph, "05-offline");
}

let browser = await launch(name, profile, binary || undefined);
try {
  await first(browser);
  await browser.quit();
  gateway.kill();
  site.close();
  browser = await launch(name, profile, binary || undefined);
  await second(browser);
  receipt.result = receipt.checks.every((entry) => entry.ok) ? "pass" : "fail";
} catch (error) {
  receipt.failure = String(error.stack);
  console.error(receipt.failure);
  try {
    receipt.text = await browser.evaluate(shown, TEXT);
    await shot(browser, shown, "failed");
  } catch {}
} finally {
  await Promise.race([browser.quit(), sleep(15_000)]);
  browser.kill();
  gateway.kill();
  site.close();
  broken.close();
  receipt.asked = asked;
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  for (const path of [profile, join(out, "site.key")]) {
    rmSync(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  }
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
