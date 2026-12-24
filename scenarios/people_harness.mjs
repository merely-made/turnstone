import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

const joined = (left, right) => Array.isArray(left) ? [...left, ...right.filter((item) =>
  !left.some((held) => JSON.stringify(held) === JSON.stringify(item)))] : right;

/** Test people, each with their own keys and identity, and one folder served on this machine. */
export async function people({ binary, djinn, custodian, pagePath, outPath }) {
  const site = join(outPath, "site");
  mkdirSync(outPath);
  cpSync(pagePath, site, { recursive: true });

  const asked = [];
  const server = createServer((request, response) => {
    const file = new URL(request.url, "http://localhost").pathname.slice(1);
    asked.push(file);
    try {
      if (!/^[\w.]+$/.test(file)) throw new Error("no");
      const bytes = readFileSync(join(site, file));
      response.writeHead(200, { "content-type": file.endsWith(".html") ? "text/html" : "application/octet-stream",
        "access-control-allow-origin": "*" });
      response.end(bytes);
    } catch {
      response.writeHead(404, { "content-type": "text/html", "access-control-allow-origin": "*" }).end("Not found");
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  const base = `http://127.0.0.1:${server.address().port}`;
  writeFileSync(join(site, "clip-folder.toml"), `page = "${base}/open.html"\n`);

  const endpoint = (door) => `\\\\.\\pipe\\people-${process.pid}-${door}`;
  const started = [];
  const until = async (what, ready) => {
    for (let tries = 0; tries < 240; tries += 1) {
      const value = ready();
      if (value) return value;
      await new Promise((done) => setTimeout(done, 500));
    }
    throw new Error(`timed out waiting for ${what}`);
  };

  async function startIdentity(person = "", { grants = [], graphs = false, reticulum } = {}) {
    const root = join(outPath, `identity${person}`);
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
    env.GRAPHSHELL_APP_ENDPOINT = endpoint(`app${person}`);
    env.GRAPHSHELL_DEVICE_ENDPOINT = endpoint(`browser${person}`);
    mkdirSync(join(root, "local", "Graphshell"), { recursive: true });
    writeFileSync(join(root, "local", "Graphshell", "lock.toml"), "session_lock = false\nsuspend = false\nidle = false\n");
    const persona = (kind, names) => names.map((name) => ({ source: "persona", name: { [kind]: name } }));
    mkdirSync(join(root, "local", "Graphshell", "settings"), { recursive: true });
    const own = {
      app: "turnstone",
      routes: [{ exact: "custody" }, { exact: "identity" }, { exact: "knot" }],
      custody: {
        operations: ["status", "watch_lock", "release", "attest", "sign", "payload", "unassociated_key", "unassociated_sign",
          "documents", "publish_device_entries", "device_agreement_key", "device_carrier_key"],
        device_labels: [{ exact: "share" }, { exact: "coop" }],
        secrets: persona("prefix", ["turnstone.place.secrets.v1/"]),
        acts: [...persona("exact", ["turnstone.clip-edition.v1"]), ...persona("prefix", ["turnstone/", "mere.gemot."])],
      },
    };
    const applications = [own];
    for (const grant of grants) {
      const held = applications.find((one) => one.app === grant.app);
      if (!held) {
        applications.push(grant);
        continue;
      }
      held.routes = joined(held.routes, grant.routes ?? []);
      for (const [name, value] of Object.entries(grant.custody ?? {})) {
        held.custody[name] = Array.isArray(value) ? joined(held.custody[name] ?? [], value) : value;
      }
    }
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
    const { client_file: clientFile, persona: owner } = await until("the test keys", () => {
      alive(keys, "the test keys");
      return keys.out.includes("\n") && JSON.parse(keys.out.split("\n")[0]);
    });
    writeFileSync(join(root, "local", "Graphshell", "settings", "clipper.json"), JSON.stringify({ applications, device_label: `Bench${person}`,
      ...(reticulum && { reticulum_address: reticulum }),
      ...(graphs && { reservoir: { enabled: true, persona: owner } }) }));
    const events = join(root, "events.jsonl");
    const resident = start(djinn, ["--dir", join(root, "vault"), "--profile", "clipper",
      "--data-root", join(root, "data"), "--app-endpoint", endpoint(`app${person}`), "--browser-endpoint", endpoint(`browser${person}`),
      "--events-file", events, "--log-file", join(root, "djinn.log"),
      "--log-filter", "warn,djinn=info", "--passphrase-fd", "0", "--custodian", clientFile]);
    resident.child.stdin.end();
    await until("the test identity", () => {
      alive(resident, "the test identity");
      return existsSync(events) && readFileSync(events, "utf8").includes('"ready"');
    });
    return { env, stop: () => resident.child.kill() };
  }

  async function run(name, scenario, env, person, address) {
    const folder = join(outPath, name);
    const [root, capture, notes, evidence, data] = ["profile", "capture", "notes", "evidence", "appdata"].map((part) => {
      mkdirSync(join(folder, part), { recursive: true });
      return join(folder, part);
    });
    mkdirSync(join(root, "application"), { recursive: true });
    writeFileSync(join(root, "application", "settings.json"), JSON.stringify({ device_label: `Bench${person ?? ""}` }));
    const kept = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith("TURNSTONE_")));
    const child = spawn(binary, address ? [address] : [], { cwd: folder, stdio: ["ignore", "pipe", "pipe"], env: {
      ...kept, LOCALAPPDATA: data, PERSONAE_PROFILE: "clipper",
      GRAPHSHELL_APP_ENDPOINT: endpoint(person === undefined ? `none-${name}` : `app${person}`),
      TURNSTONE_ROOT: root, TURNSTONE_CAPTURE_DIR: capture, TURNSTONE_KNOT_ROOT: notes, TURNSTONE_KNOT_EVIDENCE_ROOT: evidence,
      TURNSTONE_SCENARIO: resolve(here, scenario), TURNSTONE_SCENARIO_CLIP_FOLDER: site,
      CLIP_SITE: base, ...env } });
    let log = "";
    for (const stream of [child.stdout, child.stderr]) stream.on("data", (text) => { log += text; });
    const late = setTimeout(() => child.kill(), 600_000);
    await new Promise((done) => child.on("close", done));
    clearTimeout(late);
    writeFileSync(join(folder, "app.log"), log);
    let done = "no scenario.done";
    try { done = readFileSync(join(capture, "scenario.done"), "utf8"); } catch {}
    console.log(`${name}: ${done.split("\n")[0]}`);
    if (!done.startsWith("RESULT ok")) throw new Error(`${name}\n${done.slice(0, 3000)}`);
    for (const part of [root, data]) rmSync(part, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
    return done;
  }

  const stop = () => {
    for (const { child } of started.reverse()) child.kill();
    server.close();
  };
  return { base, site, asked, endpoint, startIdentity, run, until, stop };
}
