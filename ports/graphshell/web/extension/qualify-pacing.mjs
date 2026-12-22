import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, totalmem } from "node:os";
import { join, resolve } from "node:path";
import { STATE, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath) {
  console.error("usage: qualify-pacing.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR [BROWSER_BINARY]");
  process.exit(2);
}
const number = (key, fallback) => Number(process.env[`PACING_${key}`] ?? fallback);
const LOAD = { resources: number("RESOURCES", 500), pairs: number("PAIRS", 1000),
  visits: number("VISITS", 10_000), batch: 1000, live_batch: 8, frames: number("FRAMES", 900) };
const PROFILE = name === "chromium" ? process.env.PACING_PROFILE : undefined;
const TARGET = { hz: 60, interval_p95_refreshes: 1.1, interval_p99_refreshes: 2, missed_share: 0.01, input_p95_ms: 50 };

const out = resolve(outPath);
const HELD = process.env.PACING_HELD ? resolve(process.env.PACING_HELD) : null;
const reused = HELD !== null && existsSync(join(HELD, "made.json"));
mkdirSync(out);
if (HELD) mkdirSync(HELD, { recursive: true });
const packaged = join(HELD ?? out, "package");
rmSync(packaged, { recursive: true, force: true });
cpSync(resolve(packagePath), packaged, { recursive: true });
const manifest = JSON.parse(readFileSync(join(packaged, "manifest.json"), "utf8"));
manifest.permissions.push("history");
manifest.optional_permissions = manifest.optional_permissions.filter((asked) => asked !== "history");
writeFileSync(join(packaged, "manifest.json"), JSON.stringify(manifest, null, 2));
const page = join(packaged, "graph.html");
writeFileSync(page, readFileSync(page, "utf8").replace("</body>",
  '<pre id="scenario-log" hidden></pre><pre id="scenario-result" hidden></pre><div id="scenario-captures" hidden></div></body>'));
writeFileSync(join(packaged, "pacing.scn"), `settle 60
click role:button Fit graph
settle 60
timing start warm-up
settle 120
timing stop
settle 20
timing start active
settle ${LOAD.frames}
timing stop
settle 20
`);

const receipt = { browser: name, headed: true, load: LOAD, target: TARGET, package: resolve(packagePath),
  machine: { cpu: cpus()[0].model, threads: cpus().length, memory_gb: Math.round(totalmem() / 2 ** 30) }, result: "fail" };
const API = "(globalThis.browser ?? globalThis.chrome)";
const send = (message) => `${API}.runtime.sendMessage(${JSON.stringify(message)})`;

const lastVisit = new Map();
let made = 0;
const begun = Date.now() - 30 * 86_400_000;
const address = (resource) => `https://site-${resource % 50}.example.test/page-${resource}`;
function visit() {
  const pair = made % LOAD.pairs;
  const from = pair % LOAD.resources;
  const to = (from + 1 + 7 * Math.floor(pair / LOAD.resources)) % LOAD.resources;
  const at = begun + made * 60_000;
  const id = `pacing-${begun}-${made}`;
  const parent = lastVisit.get(from);
  lastVisit.set(to, id);
  made += 1;
  return { source: "browser", source_scope: { product: "browser", profile: "pacing", generation: "1" }, visit_id: id,
    parent: parent ? { kind: "visit", visit_id: parent } : { kind: "root" }, url: address(to), title: `Page ${to}`,
    favicon_url: null, referrer_url: parent ? address(from) : null, transition: "link", at_ms: at,
    original_unix_micros: at * 1000, source_is_local: true, private: false };
}

const queued = (browser, page) => browser.evaluate(page, `(async () =>
  (await ${API}.storage.local.get("graphshell.capture.queue.v1"))["graphshell.capture.queue.v1"]?.length ?? 0)()`);
async function deliver(browser, feeder, count, timeout) {
  const visits = Array.from({ length: count }, visit);
  await browser.evaluate(feeder, `(async () => {
    await ${API}.storage.local.set({ "graphshell.capture.queue.v1": ${JSON.stringify(visits)} });
    ${API}.runtime.sendMessage({ type: "capture.available" }).catch(() => {});
    return true;
  })()`);
  const from = Date.now();
  await until(`${count} visits to be kept`, async () => (await queued(browser, feeder)) === 0, timeout);
  return Date.now() - from;
}

const shot = async (browser, page, label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(page), "base64"));
const ready = (browser, page) => until("the workspace", async () => {
  const state = await browser.evaluate(page, STATE).catch(() => null);
  if (state?.errors.length) throw new Error(JSON.stringify(state.errors));
  return state?.role === "writer" && state.dataset.ready === "true" ? state : null;
}, 180_000);

const browser = await launch(name, join(HELD ?? out, "profile"), binary);
let stopActive = null;
try {
  receipt.version = await browser.version();
  const origin = await browser.install(packaged);
  const feeder = await browser.open(`${origin}/bridge.html`);
  await until("the feeding page", () => browser.evaluate(feeder, `document.readyState === "complete"`).catch(() => false));
  await browser.evaluate(feeder, send({ type: "capture.configure", policy: { enabled: true, dedupe_window_ms: 0 } }));
  if (reused) await browser.evaluate(feeder, `${API}.storage.local.set({ "graphshell.capture.queue.v1": [] }).then(() => true)`);
  let graph = await browser.open(`${origin}/graph.html`);
  await ready(browser, graph);
  await browser.activate(graph);
  receipt.replay_ms = [];
  if (reused) made = JSON.parse(readFileSync(join(HELD, "made.json"), "utf8"));
  while (made < LOAD.visits) {
    const stop = String(receipt.replay_ms.length + 1) === PROFILE ? await browser.profile(graph) : null;
    receipt.replay_ms.push(await deliver(browser, feeder, Math.min(LOAD.batch, LOAD.visits - made), 1_200_000));
    if (stop) writeFileSync(join(out, "replay.cpuprofile"), JSON.stringify(await stop()));
    receipt.kept = Object.fromEntries(Object.entries((await browser.evaluate(graph, STATE)).dataset)
      .filter(([key]) => key.startsWith("capture")));
    receipt.panel = await browser.evaluate(graph, `document.querySelector("#capture-status")?.textContent`);
    if (!Number(receipt.kept.captureBatchAccepted)) throw new Error(`no visits were kept: ${JSON.stringify([receipt.kept, receipt.panel])}`);
    console.log(`kept ${made} visits, last batch ${receipt.replay_ms.at(-1)} ms`);
  }
  if (HELD) writeFileSync(join(HELD, "made.json"), JSON.stringify(made));
  await shot(browser, graph, "replayed");
  await browser.close(graph);

  const opened = Date.now();
  graph = await browser.open(`${origin}/graph.html?scenario=pacing.scn`);
  await browser.activate(graph);
  if (PROFILE === "reopen") {
    const stop = await browser.profile(graph);
    await sleep(90_000);
    writeFileSync(join(out, "reopen.cpuprofile"), JSON.stringify(await stop()));
  }
  receipt.dataset = (await ready(browser, graph)).dataset;
  receipt.reopen_ms = Date.now() - opened;
  receipt.view = await browser.evaluate(graph, `({ size: [innerWidth, innerHeight], ratio: devicePixelRatio,
    canvas: (() => { const node = [...document.querySelectorAll('[role="group"][aria-label]')]
      .find((node) => / shown$/.test(node.getAttribute("aria-label")));
      const r = node?.getBoundingClientRect(); return r && { shown: node.getAttribute("aria-label"),
        x: r.x, y: r.y, width: r.width, height: r.height }; })() })`);
  stopActive = PROFILE === "active" ? await browser.profile(graph) : null;
  const area = receipt.view.canvas ?? { x: 300, y: 150, width: 500, height: 500 };
  const RUNNING = `document.body.dataset.scenario ?? null`;
  receipt.live_ms = [];
  let step = 0;
  let feeding = null;
  await until("the measured run", async () => {
    step += 1;
    const turn = step / 9;
    await browser.hover(graph, Math.round(area.x + area.width * (0.5 + 0.3 * Math.cos(turn))),
      Math.round(area.y + area.height * (0.5 + 0.3 * Math.sin(turn))));
    if (step % 12 === 0) {
      await browser.mouse(graph, Math.round(area.x + area.width / 2), Math.round(area.y + area.height / 2), step % 24 ? 60 : -60);
    }
    feeding ??= deliver(browser, feeder, LOAD.live_batch, 60_000)
      .then((ms) => receipt.live_ms.push(ms), (error) => { receipt.live_error = error.message; })
      .finally(() => { feeding = null; });
    const running = await browser.evaluate(graph, RUNNING);
    return running && running !== "running" ? running : null;
  }, 300_000);
  await feeding;
  await shot(browser, graph, "measured");
  receipt.scenario = (await browser.evaluate(graph, "globalThis.graphshellScenario()")).result;
  receipt.log = await browser.evaluate(graph, `document.getElementById("scenario-log")?.textContent ?? ""`);
  const active = receipt.scenario?.timings?.find((timing) => timing.label === "active");
  if (!active?.refreshes) throw new Error("the run reported no timings");
  const period = Math.max(1000 / TARGET.hz, active.refreshes.period_ms);
  receipt.checks = [
    ["95 in 100 frames within 1.1 refreshes", active.interval_ms.p95 / period, TARGET.interval_p95_refreshes],
    ["99 in 100 frames within 2 refreshes", active.interval_ms.p99 / period, TARGET.interval_p99_refreshes],
    ["fewer than 1% of refreshes missed", (active.refreshes_60hz ?? active.refreshes).missed_share, TARGET.missed_share],
    ["95 in 100 inputs shown within 50 ms", active.input_to_visible_ms?.p95 ?? Infinity, TARGET.input_p95_ms],
  ].map(([label, value, most]) => ({ label, value, most, ok: value <= most }));
  receipt.result = receipt.checks.every((check) => check.ok) && !active.hidden && !receipt.live_error ? "pass" : "fail";
} catch (error) {
  receipt.error = error.stack;
} finally {
  if (stopActive) {
    await stopActive().then((profile) => writeFileSync(join(out, "active.cpuprofile"), JSON.stringify(profile)), () => {});
  }
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await Promise.race([browser.quit(), sleep(10_000)]);
  browser.kill();
  if (!HELD) {
    rmSync(join(out, "profile"), { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
    rmSync(packaged, { recursive: true, force: true });
  }
}
console.log(JSON.stringify({ result: receipt.result, checks: receipt.checks, error: receipt.error }, null, 2));
process.exitCode = receipt.result === "pass" ? 0 : 1;
