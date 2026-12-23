import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join, resolve } from "node:path";
import { TEXT, click, enter, launch, openWorkspace, shows, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, pagePath, signerPath, outPath, binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !pagePath || !signerPath || !outPath) {
  console.error("usage: qualify-signed-clips.mjs chromium|firefox PACKAGE_DIR CLIP_PAGE_DIR SIGNER NEW_OUT_DIR [BROWSER_BINARY]");
  process.exit(2);
}
const out = resolve(outPath);
const profile = join(out, "profile");
const folder = join(out, "site");
mkdirSync(out);
cpSync(resolve(pagePath), folder, { recursive: true });

const receipt = { browser: name, headed: true, result: "fail", checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};

const requests = { first: [], second: [] };
const lost = new Set();
const TYPES = { html: "text/html", js: "text/javascript", css: "text/css", wasm: "application/wasm" };
const serve = async (which) => {
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    requests[which].push(request.url);
    if (lost.has(which)) return request.socket.destroy();
    try {
      const file = pathname.replace(/^\/clips\//, "");
      if (!/^[\w.]+$/.test(file)) throw new Error("no");
      const bytes = readFileSync(join(folder, file));
      response.writeHead(200, { "content-type": TYPES[file.split(".").at(-1)] ?? "application/octet-stream",
        "access-control-allow-origin": "*" });
      response.end(bytes);
    } catch {
      response.writeHead(404, { "access-control-allow-origin": "*" });
      response.end();
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return { server, base: `http://127.0.0.1:${server.address().port}/clips/` };
};
const [one, two] = [await serve("first"), await serve("second")];

const signed = (seed, title, body, source = "https://garden.example/compost?part=2#bins") => {
  const made = spawnSync(resolve(signerPath), [String(seed), title, source, body, folder]);
  if (made.status !== 0) throw new Error(String(made.stderr));
  const address = String(made.stdout).trim();
  return { address, file: join(folder, `${address.split("@").at(-1)}.drop`) };
};
const compost = signed(1, "Compost", "Mind the **bins**.\n\n<script>document.title = 'RAN'</script>\n\n[More](https://garden.example/more)\n");
const rival = signed(1, "Rival", "A second history.\n");
const beds = signed(3, "Beds", "Dig the **beds**.\n", "folder");
const damaged = signed(2, "Damaged", "This was changed.\n");
const bytes = readFileSync(damaged.file);
bytes[bytes.length - 3] ^= 1;
writeFileSync(damaged.file, bytes);

const shot = async (browser, page, label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(page), "base64"));
const files = (which) => requests[which].filter((url) => url.endsWith(".drop"));
let shown;

async function first(browser) {
  receipt.version = await browser.version();
  const status = `document.querySelector("#status").textContent`;
  const page = await browser.open(`${one.base}open.html#${compost.address}`);
  shown = page;
  const plain = await until("the clip in an ordinary page", async () => {
    const seen = await browser.evaluate(page, `({ status: ${status}, title: document.title, body: document.querySelector("#body")?.innerText,
      scripts: document.querySelectorAll("#body script").length, address: document.querySelector("#address")?.value,
      source: document.querySelector("#source")?.href })`).catch(() => null);
    return seen?.status.startsWith("Check") && !seen.status.startsWith("Checking") && seen;
  }, 30_000);
  check(plain.status.startsWith("Checked: this clip is unchanged"), "an ordinary page checks and shows the clip", plain);
  check(plain.address === compost.address && plain.body.includes("Mind the bins."), "the page names the same edition");
  check(plain.source === "https://garden.example/compost?part=2#bins", "the source link is whole");
  check(plain.title === "Compost" && plain.scripts === 0, "markup inside a clip does not run");
  check(!requests.first.some((url) => url.includes("knot")), "the address is not sent to the host", requests.first);
  await shot(browser, page, "01-page");
  const bad = await browser.open(`${one.base}open.html#${damaged.address}`);
  const refusal = await until("the damaged clip's refusal", async () =>
    (await browser.evaluate(bad, status).catch(() => "")).startsWith("Not shown") && browser.evaluate(bad, status), 30_000);
  check(!(await browser.evaluate(bad, `document.body.innerText`)).includes("This was changed"), "a damaged clip is not shown", refusal);

  const shared = await browser.open(`${one.base}open.html#${beds.address}`);
  const listed = await until("the folder in an ordinary page", async () => {
    const seen = await browser.evaluate(shared, `({ status: ${status}, body: document.body.innerText })`).catch(() => null);
    return seen?.status.startsWith("Check") && !seen.status.startsWith("Checking") && seen;
  }, 30_000);
  check(listed.status.startsWith("Checked: this folder is unchanged"), "an ordinary page checks a folder", listed);
  check(["notes/more.md", "Dig the beds."].every((text) => listed.body.includes(text)), "the page lists and shows its files");
  await shot(browser, shared, "01-folder");

  const graph = shown = await openWorkspace(browser, packagePath);
  await enter(browser, graph, `${one.base}open.html#${beds.address}`, "Open this signed folder");
  await shows(browser, graph, "Dig the");
  check(true, "the extension opens a folder");
  await shot(browser, graph, "02-folder");
  const before = files("first").length;
  await enter(browser, graph, `${one.base}open.html#${damaged.address}`, "Open this signed clip");
  await shows(browser, graph, "The clip could not be opened.");
  check(files("first").length === before + 1, "the extension refuses the damaged clip too");
  await enter(browser, graph, compost.address, "Open this signed clip");
  await shows(browser, graph, "no clip host is listed");
  check(true, "a bare address with no host says what is missing");

  await browser.evaluate(graph, `(() => {
    document.querySelector("#smolweb-services").value = ${JSON.stringify(`[[clip_hosts]]\nname = "Copy"\noperator = "This test"\nendpoint = "${two.base}"\n`)};
    document.querySelector("#smolweb-save").click();
  })()`);
  await until("the list to be saved", async () =>
    (await browser.evaluate(graph, `document.querySelector("#smolweb-status").textContent`)).startsWith("Saved"));
  lost.add("first");
  await enter(browser, graph, `${one.base}open.html#${compost.address}`, "Open this signed clip");
  await shows(browser, graph, "Mind the");
  check(files("second").length === 1, "with the publisher's host gone, a second host supplies the clip", requests.second);
  await shot(browser, graph, "02-clip");
  await enter(browser, graph, rival.address, "Open this signed clip");
  await shows(browser, graph, "The page was not saved");
  check(true, "a second history from the same key is refused");
}

async function second(browser) {
  const graph = shown = await openWorkspace(browser, packagePath);
  const before = requests.first.length + requests.second.length;
  await enter(browser, graph, "Compost", "Compost");
  await shows(browser, graph, "Mind the");
  await click(browser, graph, "Inspector");
  await shows(browser, graph, "Checked here: this clip is unchanged");
  const text = await browser.evaluate(graph, TEXT);
  check(text.includes("https://garden.example/compost?part=2#bins"), "the kept clip names its source");
  check(text.includes("127.0.0.1 was passed over"), "the inspector names the host that failed");
  check(requests.first.length + requests.second.length === before, "the clip reopens with every host gone");
  await shot(browser, graph, "03-offline");
}

let browser = await launch(name, profile, binary || undefined);
try {
  await first(browser);
  await browser.quit();
  one.server.close();
  two.server.close();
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
  one.server.close();
  two.server.close();
  receipt.requests = requests;
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  for (const path of [profile, folder]) rmSync(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
