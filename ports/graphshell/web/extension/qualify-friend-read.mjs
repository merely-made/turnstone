import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createServer } from "node:tls";
import { STATE, TEXT, clear, enter, launch, openWorkspace, shows, sleep, until } from "./browser-harness.mjs";

const TEST = "resident_mere::tests::joined_invitations::asked::reading::serves_a_browser_through_a_joined_machine";
const [name, packagePath, outPath, fixture] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !fixture) {
  console.error("usage: qualify-friend-read.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR MERE_RESIDENT_TESTS_EXE");
  console.error("Needs openssl. Build the tests with: cargo test -p mere-resident --lib --no-run");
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
const PAGES = {
  "/moss": "20 text/gemini\r\n# Moss garden\n\nQuiet stones and slow water.\n",
  "/long": `20 text/gemini\r\n# Long page\n\n${`A line of the garden notes.${" Moss, stone and water.".repeat(11)}\n`.repeat(2_000)}`,
  "/ferns": "20 text/gemini\r\n# Fern notes\n\nFronds uncurl in spring.\n",
};
const asked = [];
const site = createServer({ key: readFileSync(join(out, "site.key")), cert: readFileSync(join(out, "site.crt")) }, (socket) => {
  socket.on("error", () => {});
  socket.once("data", (data) => {
    const { pathname } = new URL(data.toString("utf8").trim());
    asked.push(pathname);
    socket.end(PAGES[pathname] ?? "51 Not here\r\n");
  });
});
await new Promise((done) => site.listen(0, "127.0.0.1", done));
const base = `gemini://localhost:${site.address().port}`;

// This browser has no computer of its own to ask.
process.env.GRAPHSHELL_DEVICE_ENDPOINT = `\\\\.\\pipe\\no-djinn-${process.pid}`;
const friend = spawn(resolve(fixture), [TEST, "--exact", "--ignored", "--nocapture"],
  { env: { ...process.env, FRIEND_READING_DIR: out }, stdio: ["ignore", "pipe", "pipe"] });
let said = "";
for (const stream of [friend.stdout, friend.stderr]) stream.on("data", (text) => { said += text; });
const ended = new Promise((done) => friend.on("exit", done));

let browser;
let graph;
const shot = async (label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(graph), "base64"));
const status = () => browser.evaluate(graph, `document.querySelector("#smolweb-status").textContent`);
// Return counts only. In particular, never copy the browser's local key into a receipt.
const contactCounts = () => browser.evaluate(graph, `(() => {
  const saved = JSON.parse(localStorage.getItem("graphshell.friend.v1") ?? "{}");
  const contacts = Object.values(saved.contacts ?? {}).map(text => JSON.parse(text));
  const pending = Object.values(saved.pendingFriends ?? {}).map(text => JSON.parse(text));
  return {
    people: contacts.length,
    machines: contacts.reduce((n, contact) => n + contact.attested.length, 0),
    routes: Object.keys(saved.permissions ?? {}).length,
    pending: pending.length,
    proofs: pending.every(proof => proof.relays.length === 0 && !("secret" in proof))
  };
})()`);
async function saying(words) {
  await until(`"${words}"`, async () => (await status()).includes(words), 30_000)
    .catch(async (error) => { throw new Error(`${error.message}; it said: ${await status()}`); });
}
const open = (file) => browser.evaluate(graph, `(() => {
  const input = document.querySelector("#friend-permission");
  const given = new DataTransfer();
  given.items.add(new File([${JSON.stringify(file)}], "permission.json", { type: "application/json" }));
  input.files = given.files;
  input.dispatchEvent(new Event("change", { bubbles: true }));
})()`);

try {
  await until("the friend's computer", () => {
    if (friend.exitCode !== null) throw new Error(`the friend's computer stopped: ${said.slice(-1500)}`);
    return said.includes("serving");
  }, 120_000);
  browser = await launch(name, profile);
  receipt.version = await browser.version();
  graph = await openWorkspace(browser, packagePath);

  await browser.evaluate(graph, `(() => {
    document.querySelector("#smolweb-panel").open = true;
    globalThis.madeUrl = URL.createObjectURL;
    URL.createObjectURL = (blob) => { blob.text().then((text) => { globalThis.savedRequest = text; }); return globalThis.madeUrl.call(URL, blob); };
    HTMLAnchorElement.prototype.click = function () { globalThis.savedName = this.download; };
    document.querySelector("#friend-request").click();
  })()`);
  await saying("a name needs");
  check(true, "a request without a name is refused with the reason");
  await browser.evaluate(graph, `(() => {
    document.querySelector("#friend-name").value = "Ann's laptop";
    document.querySelector("#friend-request").click();
  })()`);
  await saying("Give the file to your friend");
  const request = await until("the request", () => browser.evaluate(graph, "globalThis.savedRequest"));
  check(await browser.evaluate(graph, "globalThis.savedName") === "gemini-reading-request.json", "the request is saved as a file");
  writeFileSync(join(out, "request.part"), request);
  renameSync(join(out, "request.part"), join(out, "request.json"));
  await until("the permission", () => existsSync(join(out, "permission.json")));
  const permission = readFileSync(join(out, "permission.json"), "utf8");
  const direct = readFileSync(join(out, "direct.json"), "utf8");
  const changed = JSON.parse(permission);
  check(Boolean(changed.machine) && !JSON.parse(direct).machine, "the two files have different signing paths");

  await open(request);
  await saying("not a reading permission");
  changed.machine.certificate.expires_at_ms += 1;
  await open(JSON.stringify(changed));
  await saying("Not done");
  const refused = await contactCounts();
  check(!refused.people && !refused.routes && !refused.pending, "a wrong file and a changed machine certificate leave nothing", refused);
  await open(request);
  await saying("not a reading permission");
  const wider = JSON.parse(permission);
  wider.grant.certificate.scope.path_prefix = "/";
  await open(JSON.stringify(wider));
  await saying("Not done");
  check(!(await contactCounts()).routes, "a changed reading permission is refused");
  await open(permission);
  await saying("now reads Gemini pages for you, until");
  const held = await contactCounts();
  check(held.people === 1 && held.machines === 1 && held.pending === 1 && held.proofs && held.routes === 1,
    "the verified machine is filed under one contact and its address-free proof waits for approval", held);
  await shot("01-permission");
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);

  await enter(browser, graph, `${base}/moss`, "Read here");
  await shows(browser, graph, "Quiet stones");
  check(asked.length === 1, "a browser with no Djinn reads a Gemini page through its friend's", [...asked]);
  await shot("02-read");
  let began = Date.now();
  await enter(browser, graph, `${base}/long`, "Read here");
  await shows(browser, graph, "A line of the garden notes");
  receipt.longPageMs = Date.now() - began;
  check(true, "a page of half a megabyte arrives");

  writeFileSync(join(out, "withdraw"), "");
  await until("the signed-in friend to withdraw", () => existsSync(join(out, "withdrawn")));
  await enter(browser, graph, `${base}/ferns`, "Read here");
  await shows(browser, graph, "withdrawn");
  check(!asked.includes("/ferns"), "once withdrawn, the friend's computer reads nothing and the reason is shown", asked);
  await sleep(2000);
  await shot("03-withdrawn");
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = true`);
  await open(request);
  await saying("not a reading permission");
  await open(direct);
  await saying("now reads Gemini pages for you, until");
  const both = await contactCounts();
  check(both.people === 1 && both.machines === 1 && both.routes === 2 && both.pending === 2 && both.proofs,
    "a direct file from the same person keeps one contact with the machine proof", both);
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);
  await enter(browser, graph, `${base}/ferns`, "Read here");
  await shows(browser, graph, "Fronds uncurl");
  check(asked.filter(path => path === "/ferns").length === 1, "only the direct route can fetch after withdrawal", asked);
  const { errors } = await browser.evaluate(graph, STATE);
  check(errors.length === 0, "every page was drawn", errors);
  receipt.result = receipt.checks.every((entry) => entry.ok) ? "pass" : "fail";
} catch (error) {
  receipt.failure = String(error.stack);
  console.error(receipt.failure);
  try {
    receipt.status = await status();
    receipt.text = await browser.evaluate(graph, TEXT);
    await shot("failed");
  } catch {}
} finally {
  await Promise.race([browser?.quit(), sleep(15_000)]);
  browser?.kill();
  writeFileSync(join(out, "stop"), "");
  await Promise.race([ended, sleep(20_000)]);
  friend.kill();
  site.close();
  for (const left of ["stop", "withdraw", "withdrawn", "site.key", "site.crt", "request.json", "direct.json", "permission.json"]) rmSync(join(out, left), { force: true });
  receipt.friend = said.slice(-2000);
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await sleep(1000);
  clear(profile);
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
