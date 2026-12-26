import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { people } from "../../../../scenarios/people_harness.mjs";
import { TEXT, clear, click, enter, launch, openWorkspace, shows, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, turnstone, djinn, custodian, pagePath, address = "gemini://geminiprotocol.net/", words = "Project Gemini"] =
  process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !pagePath) {
  console.error("usage: qualify-device-read.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR TURNSTONE DJINN COOP_FIXTURE_CUSTODIAN CLIP_PAGE_DIR [PUBLIC_ADDRESS WORDS_ON_IT]");
  console.error("The browser must have the native host registered. The read goes to a public site.");
  console.error("MICRON_NODE names the smolweb-gateway example micron_node, to read a Micron page too.");
  process.exit(2);
}
const out = resolve(outPath);
const profile = join(out, "profile");
mkdirSync(out);

const receipt = { browser: name, headed: true, result: "fail", address, checks: [] };
const check = (condition, label, detail) => {
  receipt.checks.push({ label, ok: Boolean(condition), ...(detail === undefined ? {} : { detail }) });
  if (!condition) console.error(`failed: ${label}: ${JSON.stringify(detail)}`);
};
const test = await people({ binary: resolve(turnstone), djinn: resolve(djinn), custodian: resolve(custodian),
  pagePath: resolve(pagePath), outPath: join(out, "people") });
process.env.GRAPHSHELL_DEVICE_ENDPOINT = test.endpoint("browser");
const node = process.env.MICRON_NODE && spawn(resolve(process.env.MICRON_NODE), { stdio: ["ignore", "pipe", "inherit"] });
const [micron, reticulum] = node
  ? await new Promise((done) => node.stdout.once("data", (line) => done(line.toString().trim().split(" ")))) : [];

let browser;
let graph;
const shot = async (label) =>
  writeFileSync(join(out, `${label}.png`), Buffer.from(await browser.screenshot(graph), "base64"));

async function add(expected) {
  await browser.evaluate(graph, `(() => {
    document.querySelector("#smolweb-panel").open = true;
    document.querySelector("#smolweb-device").click();
  })()`);
  const status = () => browser.evaluate(graph, `document.querySelector("#smolweb-status").textContent`);
  await until(`"${expected}"`, async () => (await status()).startsWith(expected), 30_000)
    .catch(async (error) => { throw new Error(`${error.message}; it said: ${await status()}`); });
  return status();
}

async function djinnLine(pattern) {
  const line = () => browser.evaluate(graph, `document.querySelector("#smolweb-djinn").textContent`);
  await until(`the Djinn line to match ${pattern}`, async () => pattern.test(await line()), 30_000)
    .catch(async (error) => { throw new Error(`${error.message}; it said: ${await line()}`); });
  return line();
}

/** Holds words as the page menu would, then signs them. Answers the clip's link and its file. */
async function sign(words) {
  const picked = { id: randomUUID(), url: "https://garden.example/compost", title: "Compost", text: words };
  await browser.evaluate(graph, `(async () => {
    const services = "graphshell.smolweb.services.v1";
    const page = ${JSON.stringify(`share_page = "${test.base}/open.html"\n`)};
    if (!localStorage.getItem(services).startsWith("share_page")) {
      localStorage.setItem(services, page + localStorage.getItem(services));
    }
    HTMLAnchorElement.prototype.click = function () { globalThis.savedFile = [this.download, this.href]; };
    await (globalThis.browser ?? chrome).storage.session.set({ "graphshell.page.words.v1": ${JSON.stringify(picked)} });
  })()`);
  await until("the words to be shown", () => browser.evaluate(graph,
    `!document.querySelector("#words-bar").hidden && document.querySelector("#words-text").textContent === ${JSON.stringify(words)}`));
}

/** A friend shares one folder with the person at this browser and another with only themselves. */
async function sharedByAFriend() {
  const garden = join(out, "people", "Garden");
  mkdirSync(garden);
  writeFileSync(join(garden, "index.md"), "Mind the **bins**.\n");
  await test.startIdentity("-friend");
  const links = [];
  for (const person of ["", "-friend"]) {
    const card = { TURNSTONE_SCENARIO_KEY_CARD: join(out, "people", `card${person}.keycard`) };
    await test.run(`card${person}`, "key_card_save.scn", card, person);
    await test.run(`share${person}`, "named_folder_share.scn", { ...card, TURNSTONE_SCENARIO_SHARE_FOLDER: garden }, "-friend");
    links.push(readFileSync(join(test.site, "link.txt"), "utf8"));
  }
  return links;
}

try {
  browser = await launch(name, profile);
  receipt.version = await browser.version();
  graph = await openWorkspace(browser, packagePath);
  check(true, "without the service the button says why", await add("Not added"));
  check(true, "the panel says Djinn was not reached", await djinnLine(/^Not reached · Djinn is not running/));
  await shot("01-not-running");

  const identity = await test.startIdentity("", { reticulum });
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);
  await new Promise((done) => setTimeout(done, 300));
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = true`);
  check(true, "the panel says Djinn is running, and that it reads nothing yet",
    await djinnLine(/^Djinn on this computer.*: running\. It is not in the list/));
  await add("This computer now reads");
  check(true, "once added, the panel says it reads pages", await djinnLine(/running\. It is in the list below/));
  await shot("02-added");
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);

  await enter(browser, graph, address, "Read here");
  await shows(browser, graph, words);
  await shot("03-read");
  await click(browser, graph, "Inspector");
  await shows(browser, graph, "Read by Djinn on this computer, straight from the site.");
  check(true, "the page is read, and the inspector says this computer read it");
  await shot("04-inspector");

  await enter(browser, graph, "gemini://localhost/", "Read here");
  await shows(browser, graph, "private network");
  check(true, "an address inside this network is refused");

  if (micron) {
    await enter(browser, graph, `${micron}:/page/index.mu`, "Read here");
    await shows(browser, graph, "Kettle on, door open.");
    await sleep(1500);
    const said = "Reticulum encrypted this page between this computer and the node.";
    if (!(await browser.evaluate(graph, TEXT)).includes(said)) await click(browser, graph, "Inspector");
    await shows(browser, graph, said);
    check(true, "a Micron page is read through this computer");
    await shot("04-micron");
  }

  const [mine, theirs] = await sharedByAFriend();
  await enter(browser, graph, theirs, "Open this signed folder");
  await shows(browser, graph, "it does not name the profile in use here");
  check(true, "a link for someone else stays shut and says why");
  await enter(browser, graph, mine, "Open this signed folder");
  await shows(browser, graph, "Mind the");
  await sleep(1500);
  if (!(await browser.evaluate(graph, TEXT)).includes("This computer unlocked it for you.")) {
    await click(browser, graph, "Inspector");
  }
  await shows(browser, graph, "This computer unlocked it for you.");
  check(true, "a link for this person opens through this computer");
  await shot("05-unlocked");

  await sign("Mind the bins, *weekly*.\nTurn the heap.");
  await shot("06-words");
  await browser.evaluate(graph, `document.querySelector("#words-sign").click()`);
  await shows(browser, graph, "Turn the heap.");
  await until("the words to be put away", () => browser.evaluate(graph, `document.querySelector("#words-bar").hidden`));
  if (!(await browser.evaluate(graph, TEXT)).includes("Signed by this computer")) await click(browser, graph, "Inspector");
  await shows(browser, graph, "Signed by this computer");
  await click(browser, graph, "Save its file");
  const [file, bytes] = await until("the clip's file", () => browser.evaluate(graph, `(async () => {
    if (!globalThis.savedFile) return null;
    const [name, url] = globalThis.savedFile;
    return [name, [...new Uint8Array(await (await fetch(url)).arrayBuffer())]];
  })()`));
  await shot("07-signed");
  writeFileSync(join(test.site, file), Buffer.from(bytes));
  const signed = (await browser.evaluate(graph, TEXT)).match(/knot:\/\/[^\s]+/)?.[0];
  check(signed, "words from a page are signed by this computer and kept", signed);
  await click(browser, graph, "Keep on my other computers");
  await shows(browser, graph, "No other computer kept this clip · ");
  check(true, "with no other computer paired, keeping a copy elsewhere says so",
    (await browser.evaluate(graph, TEXT)).match(/No other computer kept this clip · [^\n]*/)?.[0]);
  await test.run("open-signed", "signed_clip_open.scn", { CLIP_LINK: `${test.base}/open.html#${signed}` });
  check(true, "Turnstone opens the signed words from their link");

  identity.stop();
  await sign("Nobody signs this.");
  await browser.evaluate(graph, `document.querySelector("#words-sign").click()`);
  const said = await until("the reason beside the words", () => browser.evaluate(graph, `(() => {
    const note = document.querySelector("#words-note").textContent;
    return note.startsWith("Not signed: ") && !document.querySelector("#words-bar").hidden
      && !document.querySelector("#words-sign").disabled && note;
  })()`));
  check(said.includes("is not running"), "with the service stopped the words stay, with the reason beside them", said);
  await shot("08-unsigned");
  await browser.evaluate(graph, `document.querySelector("#words-drop").click()`);
  await enter(browser, graph, `${address}?again`, "Read here");
  await shows(browser, graph, "this computer");
  receipt.stopped = await browser.evaluate(graph, TEXT);
  await shot("09-stopped");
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
  node?.kill();
  test.stop();
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await sleep(1000);
  clear(profile, join(out, "people"));
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
