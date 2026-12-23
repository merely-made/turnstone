import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { people } from "../../../../scenarios/people_harness.mjs";
import { TEXT, click, enter, launch, openWorkspace, shows, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, turnstone, djinn, custodian, pagePath, address = "gemini://geminiprotocol.net/", words = "Project Gemini"] =
  process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !pagePath) {
  console.error("usage: qualify-device-read.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR TURNSTONE DJINN COOP_FIXTURE_CUSTODIAN CLIP_PAGE_DIR [PUBLIC_ADDRESS WORDS_ON_IT]");
  console.error("The browser must have the native host registered. The read goes to a public site.");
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
  await shot("01-not-running");

  const identity = await test.startIdentity();
  await add("This computer now reads");
  await shot("02-added");
  await browser.evaluate(graph, `document.querySelector("#smolweb-panel").open = false`);

  await enter(browser, graph, address, "Read here");
  await shows(browser, graph, words);
  await shot("03-read");
  await click(browser, graph, "Inspector");
  await shows(browser, graph, "Read by this computer, straight from the site.");
  check(true, "the page is read, and the inspector says this computer read it");
  await shot("04-inspector");

  await enter(browser, graph, "gemini://localhost/", "Read here");
  await shows(browser, graph, "private network");
  check(true, "an address inside this network is refused");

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

  identity.stop();
  await enter(browser, graph, `${address}?again`, "Read here");
  await shows(browser, graph, "this computer");
  receipt.stopped = await browser.evaluate(graph, TEXT);
  await shot("06-stopped");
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
  test.stop();
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await sleep(1000);
  for (const path of [profile, join(out, "people")]) {
    rmSync(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
  }
}
console.log(`${name}: ${receipt.result}`);
process.exit(receipt.result === "pass" ? 0 : 1);
