import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { TEXT, clear, click, enter, launch, openWorkspace, shows, sleep, until } from "./browser-harness.mjs";

const TEST = "resident_holder::own_devices::tests::browser::serves_a_browser_on_a_laptop_with_a_paired_desk";
const [name, packagePath, outPath, fixture, signer] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !signer) {
  console.error("usage: qualify-kept-elsewhere.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR MERE_RESIDENT_TESTS_EXE SIGNER");
  console.error("The browser must have the native host registered. Build the tests with: cargo test -p mere-resident --lib --no-run");
  process.exit(2);
}
const out = resolve(outPath);
mkdirSync(out);
const receipt = { browser: name, headed: true, result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};
const stop = join(out, "stop");
process.env.GRAPHSHELL_DEVICE_ENDPOINT = `\\\\.\\pipe\\kept-elsewhere-${process.pid}`;
const laptop = spawn(resolve(fixture), [TEST, "--exact", "--ignored", "--nocapture"],
  { env: { ...process.env, PAIRED_LAPTOP_STOP: stop }, stdio: ["ignore", "pipe", "pipe"] });
let said = "";
for (const stream of [laptop.stdout, laptop.stderr]) stream.on("data", (text) => { said += text; });
const ended = new Promise((done) => laptop.on("exit", done));

const made = spawnSync(resolve(signer), ["1", "Compost", "https://garden.example/compost", "Turn the heap.\n", out]);
if (made.status !== 0) throw new Error(String(made.stderr));
const address = String(made.stdout).trim();
const file = `${address.split("@").at(-1)}.drop`;
const site = createServer((request, response) => {
  const found = request.url.endsWith(`/${file}`);
  response.writeHead(found ? 200 : 404, { "access-control-allow-origin": "*" });
  response.end(found ? readFileSync(join(out, file)) : "");
});
await new Promise((done) => site.listen(0, "127.0.0.1", done));

let browser;
let graph;
const profiles = [];
async function start(label) {
  await browser?.quit();
  const profile = join(out, label);
  profiles.push(profile);
  browser = await launch(name, profile);
  receipt.version = await browser.version();
  graph = await openWorkspace(browser, packagePath);
}
const shot = async (label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(graph), "base64"));
async function inspect(text) {
  await sleep(1500);
  if (!(await browser.evaluate(graph, TEXT)).includes(text)) await click(browser, graph, "Inspector");
  await shows(browser, graph, text);
}

try {
  await until("the paired computers", () => {
    if (laptop.exitCode !== null) throw new Error(`the paired computers stopped: ${said.slice(-1500)}`);
    return said.includes("serving");
  }, 120_000);
  await start("first");
  await enter(browser, graph, `http://127.0.0.1:${site.address().port}/open.html#${address}`, "Open this signed clip");
  await shows(browser, graph, "Turn the heap.");
  await inspect("Signed clip");
  await click(browser, graph, "Keep on my other computers");
  await shows(browser, graph, "Kept on Desk");
  check(true, "an open clip is kept on the paired computer");
  await shot("01-kept");

  site.close();
  site.closeAllConnections();
  await start("second");
  await enter(browser, graph, address, "Open this signed clip");
  await shows(browser, graph, "Turn the heap.");
  await inspect("your computers");
  check(true, "a browser that never had the clip opens it from there, with its site gone");
  await shot("02-opened");

  writeFileSync(stop, "");
  await ended;
  check(laptop.exitCode === 0, "the paired computers shut down cleanly", said.slice(-300));
  receipt.result = receipt.checks.every((entry) => entry.ok) ? "pass" : "fail";
} catch (error) {
  receipt.failure = String(error.stack);
  console.error(receipt.failure);
  try {
    receipt.text = await browser.evaluate(graph, TEXT);
    await shot("failed");
  } catch {}
} finally {
  await Promise.race([browser?.quit(), sleep(15_000)]);
  browser?.kill();
  writeFileSync(stop, "");
  await Promise.race([ended, sleep(20_000)]);
  laptop.kill();
  site.close();
  site.closeAllConnections();
  rmSync(stop, { force: true });
  receipt.computers = said.slice(-2000);
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await sleep(1000);
  clear(...profiles);
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
