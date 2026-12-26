// Leaves an open workspace alone and counts the pictures of it with an area left black.
// IDLE_HELD reuses the full graph a qualify-pacing.mjs run kept with PACING_HELD.
import { cpSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { STATE, clear, launch, sleep, until } from "./browser-harness.mjs";

const [name, packagePath, outPath, backend = "webgpu", binary] = process.argv.slice(2);
if (!["chromium", "firefox"].includes(name) || !packagePath || !outPath) {
  console.error("usage: qualify-idle-frames.mjs chromium|firefox PACKAGE_DIR NEW_OUT_DIR [webgpu|webgl2] [BROWSER_BINARY]");
  process.exit(2);
}
const SHOTS = 24;
const out = resolve(outPath);
mkdirSync(out);
const HELD = process.env.IDLE_HELD ? resolve(process.env.IDLE_HELD) : null;
const packaged = join(HELD ?? out, "package");
if (!HELD) cpSync(resolve(packagePath), packaged, { recursive: true });

/** How many colours the picture holds, and the percentage of it that is pure black. */
const look = (png) => `(async () => {
  const image = new Image();
  image.src = "data:image/png;base64,${png}";
  await image.decode();
  const canvas = Object.assign(document.createElement("canvas"), { width: 160, height: 100 });
  const context = canvas.getContext("2d");
  context.imageSmoothingEnabled = false;
  context.drawImage(image, 0, 0, 160, 100);
  const seen = new Set();
  let black = 0;
  const { data } = context.getImageData(0, 0, 160, 100);
  for (let at = 0; at < data.length; at += 4) {
    seen.add((data[at] >> 3) << 10 | (data[at + 1] >> 3) << 5 | data[at + 2] >> 3);
    if (data[at] + data[at + 1] + data[at + 2] === 0) black += 1;
  }
  return { colours: seen.size, black: Math.round(black / 160) };
})()`;

const browser = await launch(name, join(HELD ?? out, "profile"), binary);
const receipt = { browser: name, backend, result: "fail", shots: [] };
try {
  receipt.version = await browser.version();
  const origin = await browser.install(packaged);
  const graph = await browser.open(`${origin}/graph.html?render_backend=${backend}`);
  const state = await until("the workspace", async () => {
    const seen = await browser.evaluate(graph, STATE).catch(() => null);
    if (seen?.errors.length) throw new Error(JSON.stringify(seen.errors));
    return seen?.dataset.ready === "true" ? seen : null;
  }, 180_000);
  receipt.used = state.dataset.selectedRenderBackend;
  await browser.activate(graph);
  await sleep(3000);
  for (let shot = 0; shot < SHOTS; shot += 1) {
    const png = await browser.screenshot(graph);
    const seen = await browser.evaluate(graph, look(png));
    receipt.shots.push(seen);
    writeFileSync(join(out, `${String(shot).padStart(2, "0")}-${seen.black}.png`), Buffer.from(png, "base64"));
    await sleep(1500);
  }
  receipt.blank = receipt.shots.filter(({ colours, black }) => black > 1 || colours <= 8).length;
  receipt.result = receipt.used === backend && receipt.blank === 0 ? "pass" : "fail";
} catch (error) {
  receipt.error = error.stack;
} finally {
  writeFileSync(join(out, "receipt.json"), `${JSON.stringify(receipt, null, 2)}\n`);
  await Promise.race([browser.quit(), sleep(10_000)]);
  browser.kill();
  if (!HELD) clear(join(out, "profile"), packaged);
}
console.log(JSON.stringify(receipt));
process.exitCode = receipt.result === "pass" ? 0 : 1;
