// Opens a tune another computer owns, changes it, and asks for what it should refuse.
// Start its owner first, with --bind and --advertise set to an address on the network, not 127.0.0.1:
// c4_webrtc_host --endpoint woodshed-tune --pack FILE --component FILE --tune FILE
// A tune takes notation once, so give each run a new one. LIVE_TUNE=late has the owner write it first.
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { STATE, clear, click, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, signal = "http://127.0.0.1:8788"] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath) {
  console.error("usage: qualify-live-tune.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR [SIGNAL_URL]");
  process.exit(2);
}
const out = resolve(outPath);
mkdirSync(out);
const packaged = join(out, "package");
cpSync(resolve(packagePath), packaged, { recursive: true });
const loader = join(packaged, "loader.js");
writeFileSync(join(packaged, "watch-peers.js"), `const Peer = RTCPeerConnection;
globalThis.peers = [];
globalThis.RTCPeerConnection = class extends Peer { constructor(...given) { super(...given); globalThis.peers.push(this); } };
`);
writeFileSync(loader, `import "./watch-peers.js";\n${readFileSync(loader, "utf8")}`);

const receipt = { browser: name, headed: true, signal, result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};
const owner = async (method, path) => (await fetch(`${signal}${path}`, { method })).text();
const kept = async () => {
  const [revision, fingerprint] = (await owner("GET", "/tune")).split(" ");
  return { revision: Number(revision), fingerprint };
};
const same = (a, b) => a.revision === b.revision && a.fingerprint === b.fingerprint;

const PRESS = (label) => `(() => {
  const button = [...document.querySelectorAll('button, [role="button"]')]
    .find((node) => (node.getAttribute("aria-label") || node.textContent).trim().startsWith(${JSON.stringify(label)}));
  button?.click();
  return Boolean(button);
})()`;
// The page cannot hear of the owner's change while this request holds it, so its next ask is for the old revision.
const LATE_ASK = `(() => {
  const change = new XMLHttpRequest();
  change.open("POST", ${JSON.stringify(`${signal}/nudge`)}, false);
  change.send();
  return { answered: change.responseText, asked: ${PRESS("Write")} };
})()`;
const ROUTE = `(async () => {
  for (const peer of [...globalThis.peers].reverse()) {
    if (peer.connectionState !== "connected") continue;
    const stats = [...(await peer.getStats()).values()];
    const pair = stats.find((entry) => entry.type === "candidate-pair" && (entry.selected || (entry.nominated && entry.state === "succeeded")));
    const end = (id) => { const found = stats.find((entry) => entry.id === id); return found && { type: found.candidateType, protocol: found.protocol, address: found.address }; };
    return pair && { local: end(pair.localCandidateId), remote: end(pair.remoteCandidateId) };
  }
  return null;
})()`;

let browser;
let graph;
const shot = async (label) => writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(graph), "base64"));
const look = async () => {
  const state = await browser.evaluate(graph, STATE);
  return { state: state.dataset.remoteState, revision: Number(state.dataset.remoteRevision), texts: state.texts, said: state.texts.slice(state.texts.lastIndexOf("Remote session")), errors: state.errors };
};
const press = (label) => until(`button ${label}`, () => browser.evaluate(graph, PRESS(label)), 30_000);
const shown = ({ revision, fingerprint }) => until(`revision ${revision} on screen`, async () => {
  const seen = await look();
  return seen.state === "open" && seen.texts.includes(`Chart source revision ${fingerprint}`) ? seen : null;
}, 45_000).catch(async (error) => { throw new Error(`${error.message}; ${JSON.stringify(await look())}`); });

try {
  let now = await kept();
  receipt.start = now;
  browser = await launch(name, join(out, "profile"));
  receipt.version = await browser.version();
  const origin = await browser.install(packaged);
  graph = await browser.open(`${origin}/graph.html?signal=${encodeURIComponent(signal)}`);
  await browser.activate(graph);
  await until("the workspace", async () => (await browser.evaluate(graph, STATE).catch(() => null))?.dataset.ready === "true", 90_000);
  await until("the link to open", async () => (await look()).state === "open", 30_000);
  await click(browser, graph, "Inspector");
  await sleep(1500);
  const listed = (label) => browser.evaluate(graph, `[...document.querySelectorAll('[role="button"]')].some((node) => node.textContent.trim() === ${JSON.stringify(label)})`);
  if (!(await listed("Remote mount"))) await click(browser, graph, "Remote session");
  await click(browser, graph, "Remote mount");
  let seen = await shown(now);
  check(seen.texts.some((text) => text.includes("Woodshed tune kept on")), "the page says whose tune it is", seen.texts.slice(0, 12));
  receipt.route = await browser.evaluate(graph, ROUTE);
  check(receipt.route, "a peer connection carries it", receipt.route);
  await shot("opened");

  if (process.env.LIVE_TUNE === "late") {
    const late = await browser.evaluate(graph, LATE_ASK);
    await sleep(3000);
    const after = await kept();
    seen = await look();
    check(late.asked && after.revision === Number(late.answered) && after.revision > now.revision, "the owner writes, and an ask for the old revision changes nothing", { late, after });
    check(seen.said.some((text) => text.startsWith("Stale")), "the page says why", seen.said);
    await shot("late");
    now = after;
    await shown(now);
  } else {
    await press("Write");
    await until("the owner's new revision", async () => (await kept()).revision > now.revision, 20_000);
    now = await kept();
    await shown(now);
    check(true, "writing notation changes the owner's tune, and the page follows", now);
    await shot("written");
  }

  await press("Disconnect");
  await until("the link to close", async () => (await look()).state !== "open", 20_000);
  await sleep(1000);
  check(same(await kept(), now), "disconnecting changes nothing", await look().then(({ state, said }) => ({ state, said })));
  await shot("disconnected");
  await press("Reconnect");
  await shown(now);
  check(same(await kept(), now), "reconnecting is admitted again and shows the same revision", now);

  receipt.withdrawn = await owner("POST", "/withdraw");
  check(/^withdrawn [1-9]/.test(receipt.withdrawn), "the owner withdraws the permission", receipt.withdrawn);
  await browser.evaluate(graph, PRESS("Write"));
  await sleep(4000);
  seen = await look();
  check(same(await kept(), now), "an ask after that changes nothing", await kept());
  receipt.afterWithdrawal = { state: seen.state, said: seen.said };
  check(seen.said.some((text) => text.includes("revoked")), "the page says why", receipt.afterWithdrawal);
  await shot("withdrawn");
  check(seen.errors.length === 0, "no page errors", seen.errors);
  receipt.result = receipt.checks.every(({ ok }) => ok) ? "pass" : "fail";
} catch (error) {
  receipt.error = error.stack;
  if (graph) await shot("stuck").catch(() => {});
} finally {
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  if (browser) {
    await Promise.race([browser.quit(), sleep(10_000)]);
    browser.kill();
  }
  clear(join(out, "profile"), packaged);
}
console.log(JSON.stringify(receipt, null, 1));
process.exitCode = receipt.result === "pass" ? 0 : 1;
