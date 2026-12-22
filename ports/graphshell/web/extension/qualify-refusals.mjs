import { mkdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { STATE, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath) {
  console.error("usage: qualify-refusals.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR [BROWSER_BINARY]");
  process.exit(2);
}
const out = resolve(outPath);
mkdirSync(out);
const site = createServer((request, response) => {
  response.writeHead(200, { "content-type": "text/html; charset=utf-8" });
  response.end("<!doctype html><title>Private garden</title><p><a href='/bins'>PRIVATEWORD</a></p>");
});
await new Promise((done) => site.listen(0, "127.0.0.1", done));
const page = `http://127.0.0.1:${site.address().port}/`;

const receipt = { browser: name, headed: true, result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), detail });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};
const STORED = `(async () => JSON.stringify(
  await (globalThis.browser ?? globalThis.chrome).storage.local.get(null)).includes("PRIVATEWORD"))()`;
const text = (selector) => `document.querySelector(${JSON.stringify(selector)})?.textContent ?? ""`;

async function permission(browser, graph) {
  const ask = async () => {
    const at = await browser.evaluate(graph, `(() => {
      document.querySelector("#keep-panel").open = true;
      const button = document.querySelector("#keep-enable");
      button.scrollIntoView({ block: "center" });
      const r = button.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    })()`);
    await browser.mouse(graph, at.x, at.y);
  };
  const held = () => browser.evaluate(graph,
    `(globalThis.browser ?? globalThis.chrome).permissions.contains({ origins: ["<all_urls>"] })`);
  check(!(await held()), "no access to pages before asking");
  await ask();
  await sleep(1500);
  receipt.asking = await browser.evaluate(graph, text("#keep-status"));
  receipt.question = await browser.answerPermission(false);
  const refused = await until("the refusal is explained", async () => {
    const now = await browser.evaluate(graph, text("#keep-status"));
    return now.includes("not granted") ? now : null;
  });
  check(refused.includes("Nothing is kept"), "declining explains that nothing is kept", refused);
  check(!(await held()), "declining leaves no access");
  await ask();
  await browser.answerPermission(true);
  await until("access is granted", held);
  await until("page text is on", async () =>
    (await browser.evaluate(graph, text("#keep-status")).catch(() => "")).startsWith("Keeping page text"), 90_000);
  await browser.evaluate(graph, `(document.querySelector("#keep-disable").click(), true)`);
  await until("access is given back", async () => !(await held()));
  check(true, "accepting turns page text on, and stopping gives the access back");
}

async function privateWindow(browser, graph) {
  const hidden = await browser.openPrivate(page);
  await until("the private page", () => browser.evaluate(hidden, `document.readyState === "complete"`));
  await browser.chooseFromMenu(hidden, "Keep this page's links", 400, 300);
  const last = await until("the refusal is shown", async () =>
    (await browser.evaluate(graph, text("#page-last"))) || null);
  check(/private/i.test(last), "a private window's page is refused, with the reason", last);
  check(!(await browser.evaluate(graph, STORED)), "nothing from the private page is stored");
}

async function clipboard(browser, graph) {
  const other = await browser.open(page);
  await browser.activate(other);
  await sleep(500);
  const status = await browser.evaluate(graph,
    `navigator.clipboard.writeText("x").then(() => "written", (error) => error.name)`);
  check(status === "NotAllowedError", "the browser refuses the clipboard while the workspace is in the background", status);
  await browser.close(other);
}

const browser = await launch(name, join(out, "profile"), binary);
try {
  receipt.version = await browser.version();
  await browser.allowPrivate?.();
  const origin = await browser.install(resolve(packagePath));
  const graph = await browser.open(`${origin}/graph.html`);
  await until("the workspace", async () => {
    const state = await browser.evaluate(graph, STATE).catch(() => null);
    return state?.role === "writer" && state.dataset.ready === "true";
  }, 90_000);
  if (browser.answerPermission) await permission(browser, graph);
  if (browser.openPrivate) await privateWindow(browser, graph);
  if (browser.name === "chromium") await clipboard(browser, graph);
  writeFileSync(join(out, "last.png"), Buffer.from(await browser.screenshot(graph), "base64"));
  receipt.result = receipt.checks.every((entry) => entry.ok) ? "pass" : "fail";
} catch (error) {
  receipt.failure = String(error.stack);
  console.error(receipt.failure);
} finally {
  await browser.quit().catch(() => {});
  browser.kill();
  site.close();
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  console.log(`${name}: ${receipt.result}`);
}
process.exit(receipt.result === "pass" ? 0 : 1);
