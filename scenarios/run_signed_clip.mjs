import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [binary, djinn, custodian, pagePath, outPath] = process.argv.slice(2).map((path) => resolve(path));
if (!outPath) {
  console.error("usage: run_signed_clip.mjs TURNSTONE DJINN COOP_FIXTURE_CUSTODIAN CLIP_PAGE_DIR NEW_OUT_DIR");
  process.exit(2);
}
const here = dirname(fileURLToPath(import.meta.url));
const site = join(outPath, "site");
mkdirSync(outPath);
cpSync(pagePath, site, { recursive: true });
writeFileSync(join(site, "source.html"),
  "<!doctype html><title>Compost</title><h1>Compost</h1><p>Mind the bins. Turn them weekly.</p>");

const garden = join(outPath, "Garden");
mkdirSync(garden);
writeFileSync(join(garden, "index.md"), "Mind the **bins**.\n");
writeFileSync(join(garden, ".env"), "secret");

const asked = [];
const server = createServer((request, response) => {
  const file = new URL(request.url, "http://localhost").pathname.slice(1);
  asked.push(file);
  try {
    if (!/^[\w.]+$/.test(file)) throw new Error("no");
    const bytes = readFileSync(join(site, file));
    response.writeHead(200, { "content-type": file.endsWith(".html") ? "text/html" : "application/octet-stream" });
    response.end(bytes);
  } catch {
    response.writeHead(404, { "content-type": "text/html" }).end("Not found");
  }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const base = `http://127.0.0.1:${server.address().port}`;
writeFileSync(join(site, "clip-folder.toml"), `page = "${base}/open.html"\n`);

const endpoint = (door) => `\\\\.\\pipe\\signed-clip-${process.pid}-${door}`;
const started = [];
const until = async (what, ready) => {
  for (let tries = 0; tries < 240; tries += 1) {
    const value = ready();
    if (value) return value;
    await new Promise((done) => setTimeout(done, 500));
  }
  throw new Error(`timed out waiting for ${what}`);
};

async function startIdentity() {
  const root = join(outPath, "identity");
  const env = {};
  for (const name of ["SystemRoot", "SystemDrive", "windir", "PATH", "ComSpec", "NUMBER_OF_PROCESSORS"]) {
    if (process.env[name]) env[name] = process.env[name];
  }
  for (const [name, part] of Object.entries({ LOCALAPPDATA: "local", XDG_DATA_HOME: "local", APPDATA: "roaming",
    USERPROFILE: "home", HOME: "home", XDG_CONFIG_HOME: "config", XDG_CACHE_HOME: "cache", XDG_RUNTIME_DIR: "runtime",
    TEMP: "tmp", TMP: "tmp", TMPDIR: "tmp", MERE_ROOT: "mere" })) {
    env[name] = join(root, part);
    mkdirSync(env[name], { recursive: true });
  }
  env.GRAPHSHELL_APP_ENDPOINT = endpoint("app");
  env.GRAPHSHELL_DEVICE_ENDPOINT = endpoint("browser");
  mkdirSync(join(root, "local", "Graphshell"), { recursive: true });
  writeFileSync(join(root, "local", "Graphshell", "lock.toml"), "session_lock = false\nsuspend = false\nidle = false\n");
  const persona = (kind, names) => names.map((name) => ({ source: "persona", name: { [kind]: name } }));
  mkdirSync(join(root, "local", "Graphshell", "settings"), { recursive: true });
  writeFileSync(join(root, "local", "Graphshell", "settings", "clipper.json"), JSON.stringify({ applications: [{
    app: "turnstone",
    routes: [{ exact: "custody" }, { exact: "identity" }, { exact: "knot" }],
    custody: {
      operations: ["status", "watch_lock", "release", "attest", "sign", "payload", "unassociated_key", "unassociated_sign"],
      secrets: persona("prefix", ["turnstone.place.secrets.v1/"]),
      acts: [...persona("exact", ["turnstone.clip-edition.v1"]), ...persona("prefix", ["turnstone/", "mere.gemot."])],
    },
  }] }));
  const passphrase = randomBytes(24).toString("base64url");
  const start = (program, args) => {
    const child = spawn(program, args, { env, stdio: ["pipe", "pipe", "pipe"] });
    const seen = { child, out: "", err: "" };
    child.stdout.on("data", (text) => { seen.out += text; });
    child.stderr.on("data", (text) => { seen.err += text; });
    child.stdin.write(`${passphrase}\n`);
    started.push(seen);
    return seen;
  };
  const alive = (seen, what) => {
    if (seen.child.exitCode !== null) throw new Error(`${what} stopped: ${seen.err.slice(-2000)}`);
  };
  const keys = start(custodian, [join(root, "custodian"), "clipper"]);
  const { client_file: clientFile } = await until("the test keys", () => {
    alive(keys, "the test keys");
    return keys.out.includes("\n") && JSON.parse(keys.out.split("\n")[0]);
  });
  const events = join(root, "events.jsonl");
  const resident = start(djinn, ["--dir", join(root, "vault"), "--profile", "clipper",
    "--data-root", join(root, "data"), "--app-endpoint", endpoint("app"), "--browser-endpoint", endpoint("browser"),
    "--events-file", events, "--log-file", join(root, "djinn.log"),
    "--log-filter", "warn,djinn=info", "--passphrase-fd", "0", "--custodian", clientFile]);
  resident.child.stdin.end();
  await until("the test identity", () => {
    alive(resident, "the test identity");
    return existsSync(events) && readFileSync(events, "utf8").includes('"ready"');
  });
}

async function run(name, scenario, env) {
  const folder = join(outPath, name);
  const [root, capture, notes, evidence, data] = ["profile", "capture", "notes", "evidence", "appdata"].map((part) => {
    mkdirSync(join(folder, part), { recursive: true });
    return join(folder, part);
  });
  const kept = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("TURNSTONE_")));
  const child = spawn(binary, [], { cwd: folder, stdio: ["ignore", "pipe", "pipe"], env: {
    ...kept, LOCALAPPDATA: data, PERSONAE_PROFILE: "clipper",
    GRAPHSHELL_APP_ENDPOINT: endpoint(name.startsWith("share") ? "app" : `none-${name}`),
    TURNSTONE_ROOT: root, TURNSTONE_CAPTURE_DIR: capture, TURNSTONE_KNOT_ROOT: notes, TURNSTONE_KNOT_EVIDENCE_ROOT: evidence,
    TURNSTONE_SCENARIO: join(here, scenario), TURNSTONE_SCENARIO_CLIP_FOLDER: site,
    TURNSTONE_SCENARIO_SHARE_FOLDER: garden, CLIP_SITE: base, ...env } });
  let log = "";
  for (const stream of [child.stdout, child.stderr]) stream.on("data", (text) => { log += text; });
  const late = setTimeout(() => child.kill(), 240_000);
  await new Promise((done) => child.on("close", done));
  clearTimeout(late);
  writeFileSync(join(folder, "app.log"), log);
  let done = "no scenario.done";
  try { done = readFileSync(join(capture, "scenario.done"), "utf8"); } catch {}
  console.log(`${name}: ${done.split("\n")[0]}`);
  if (!done.startsWith("RESULT ok")) throw new Error(`${name}\n${done.slice(0, 3000)}`);
  return done;
}

try {
  await startIdentity();
  await run("share", "signed_clip_share.scn", {});
  const link = readFileSync(join(site, "link.txt"), "utf8");
  const [file] = readdirSync(site).filter((name) => name.endsWith(".drop"));
  asked.length = 0;
  await run("open", "signed_clip_open.scn", { CLIP_LINK: link });
  if (asked.some((name) => name !== file)) throw new Error(`opening asked for ${asked}`);
  const bytes = readFileSync(join(site, file));
  bytes[bytes.length - 3] ^= 1;
  writeFileSync(join(site, file), bytes);
  await run("refused", "signed_clip_refused.scn", { CLIP_LINK: link });
  await run("share-folder", "signed_folder_share.scn", {});
  const folderLink = readFileSync(join(site, "link.txt"), "utf8");
  if (!folderLink.includes("/folder@")) throw new Error(`not a folder link: ${folderLink}`);
  await run("open-folder", "signed_folder_open.scn", { CLIP_LINK: folderLink });
  console.log("signed clip: pass");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  for (const { child } of started.reverse()) child.kill();
  server.close();
}
