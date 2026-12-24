import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const BROWSERS = {
  chromium: { win32: "C:/Program Files/Google/Chrome/Application/chrome.exe",
    darwin: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", linux: "google-chrome" },
  firefox: { win32: "C:/Program Files/Mozilla Firefox/firefox.exe",
    darwin: "/Applications/Firefox.app/Contents/MacOS/firefox", linux: "firefox" },
};
const FIREFOX_ID = "graphshell@mere.systems";
const FIREFOX_ORIGIN = "6b1f3c3a-6c5d-4a0e-9a51-0c1d6d1f7a10";

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Deletes what a run made. Chrome can hold its profile a while after it exits, which is no reason to fail. */
export function clear(...paths) {
  for (const path of paths) {
    try {
      rmSync(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
    } catch (error) {
      console.error(`left behind: ${error.message}`);
    }
  }
}
const between = (from, to, steps) => Array.from({ length: steps }, (_, index) => (index + 1) / steps)
  .map((part) => ({ x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part }));

export async function until(label, read, timeout = 60_000) {
  const deadline = Date.now() + timeout;
  for (;;) {
    const value = await read();
    if (value) return value;
    if (Date.now() > deadline) throw new Error(`timed out: ${label}`);
    await sleep(200);
  }
}

function protocol(send) {
  let sequence = 0;
  const waiting = new Map();
  return {
    receive(text) {
      const reply = JSON.parse(text);
      const pending = waiting.get(reply.id);
      if (!pending) return;
      waiting.delete(reply.id);
      if (reply.error) pending.reject(new Error(`${pending.method}: ${JSON.stringify(reply)}`));
      else pending.resolve(reply.result ?? {});
    },
    call(method, params = {}, fields = {}, wait = 40_000) {
      const id = ++sequence;
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error(`no reply: ${method}`)), wait);
        const settle = (finish) => (value) => { clearTimeout(timer); finish(value); };
        waiting.set(id, { method, resolve: settle(resolve), reject: settle(reject) });
        send(JSON.stringify({ id, method, params, ...fields }));
      });
    },
  };
}

const exited = (child) => new Promise((resolve) => {
  if (child.exitCode !== null) resolve();
  else child.once("exit", resolve);
});

function stop(child) {
  if (child.exitCode !== null) return;
  if (process.platform === "win32") spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"]);
  else child.kill("SIGKILL");
}

async function chromium(profile, binary) {
  const child = spawn(binary, [`--user-data-dir=${profile}`, "--remote-debugging-pipe",
    "--enable-unsafe-extension-debugging", "--no-first-run", "--no-default-browser-check",
    "--disable-features=CalculateNativeWinOcclusion", "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
    "--window-size=1400,950", "about:blank"],
  { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
  const wire = protocol((text) => child.stdio[3].write(`${text}\0`));
  let held = Buffer.alloc(0);
  child.stdio[4].on("data", (data) => {
    held = Buffer.concat([held, data]);
    for (let end = held.indexOf(0); end >= 0; end = held.indexOf(0)) {
      wire.receive(held.subarray(0, end).toString("utf8"));
      held = held.subarray(end + 1);
    }
  });
  let extension;
  const attach = async (targetId) => {
    const { sessionId } = await wire.call("Target.attachToTarget", { targetId, flatten: true });
    return { targetId, sessionId };
  };
  const browser = {
    name: "chromium",
    version: async () => (await wire.call("Browser.getVersion")).product,
    async install(path) {
      extension = (await wire.call("Extensions.loadUnpacked", { path })).id;
      return `chrome-extension://${extension}`;
    },
    async open(url) {
      const { targetId } = await wire.call("Target.createTarget", { url });
      return attach(targetId);
    },
    async find(prefix) {
      const { targetInfos } = await wire.call("Target.getTargets");
      const found = targetInfos.find((info) => info.type === "page" && info.url.startsWith(prefix));
      return found ? attach(found.targetId) : null;
    },
    activate: (page) => wire.call("Target.activateTarget", { targetId: page.targetId }),
    close: (page) => wire.call("Target.closeTarget", { targetId: page.targetId }),
    async evaluate(page, expression) {
      const result = await wire.call("Runtime.evaluate",
        { expression, returnByValue: true, awaitPromise: true, userGesture: true }, { sessionId: page.sessionId });
      if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
      return result.result.value;
    },
    async profile(page) {
      const target = { sessionId: page.sessionId };
      await wire.call("Profiler.enable", {}, target);
      await wire.call("Profiler.start", {}, target);
      return async () => (await wire.call("Profiler.stop", {}, target, 300_000)).profile;
    },
    screenshot: async (page) => (await wire.call("Page.captureScreenshot", {}, { sessionId: page.sessionId })).data,
    async mouse(page, x, y, wheel) {
      const point = (type, more = {}) => wire.call("Input.dispatchMouseEvent", { type, x, y, ...more },
        { sessionId: page.sessionId });
      await point("mouseMoved");
      if (wheel) return point("mouseWheel", { deltaX: 0, deltaY: wheel });
      await point("mousePressed", { button: "left", buttons: 1, clickCount: 1 });
      return point("mouseReleased", { button: "left", clickCount: 1 });
    },
    hover: (page, x, y) => wire.call("Input.dispatchMouseEvent", { type: "mouseMoved", x, y }, { sessionId: page.sessionId }),
    async drag(page, from, to, steps = 20) {
      const point = (type, x, y, more = {}) => wire.call("Input.dispatchMouseEvent", { type, x, y, button: "left", ...more },
        { sessionId: page.sessionId });
      await point("mousePressed", from.x, from.y, { buttons: 1, clickCount: 1 });
      for (const { x, y } of between(from, to, steps)) {
        await point("mouseMoved", x, y, { buttons: 1 });
        await sleep(16);
      }
      await point("mouseReleased", to.x, to.y, { clickCount: 1 });
    },
    async tab(page) {
      for (const type of ["rawKeyDown", "keyUp"]) {
        await wire.call("Input.dispatchKeyEvent", { type, key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 },
          { sessionId: page.sessionId });
      }
    },
    async type(page, text) {
      for (const key of text) {
        const send = (type, more = {}) => wire.call("Input.dispatchKeyEvent", { type, key, ...more },
          { sessionId: page.sessionId });
        await send("keyDown", { text: key });
        await send("keyUp");
      }
    },
    async pressAction(url) {
      const { targetInfos } = await wire.call("Target.getTargets", { filter: [{ type: "tab" }] });
      const tab = targetInfos.find((info) => info.url.startsWith(url));
      if (!tab) throw new Error(`no tab: ${url}`);
      const pages = async () => (await wire.call("Target.getTargets")).targetInfos
        .filter((info) => info.type === "page" && info.url.startsWith(`chrome-extension://${extension}/`))
        .map((info) => info.targetId);
      const open = new Set(await pages());
      await wire.call("Extensions.triggerAction", { id: extension, targetId: tab.targetId });
      return attach(await until("the page the toolbar button opens",
        async () => (await pages()).find((target) => !open.has(target))));
    },
    async quit() {
      await wire.call("Browser.close").catch(() => {});
      await exited(child);
    },
    kill: () => stop(child),
  };
  return browser;
}

async function firefox(profile, binary) {
  mkdirSync(profile, { recursive: true });
  writeFileSync(join(profile, "user.js"), [
    ["extensions.webextensions.uuids", JSON.stringify({ [FIREFOX_ID]: FIREFOX_ORIGIN })],
    ["browser.shell.checkDefaultBrowser", false], ["browser.aboutwelcome.enabled", false],
    ["datareporting.policy.dataSubmissionEnabled", false],
    ["widget.windows.window_occlusion_tracking.enabled", false], ["widget.windows.window_occlusion_tracking_display_state.enabled", false],
  ].map(([name, value]) => `user_pref(${JSON.stringify(name)}, ${JSON.stringify(value)});\n`).join(""));
  const server = join(profile, "WebDriverBiDiServer.json");
  rmSync(server, { force: true });
  const child = spawn(binary, ["--wait-for-browser", "--no-remote", "--profile", profile, "--remote-debugging-port", "0",
    "--remote-allow-system-access", "--width", "1400", "--height", "950", "about:blank"],
  { stdio: "ignore", env: { ...process.env, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS: "1" } });
  const address = await until("Firefox's address", () => {
    try {
      const { ws_host: host, ws_port: port } = JSON.parse(readFileSync(server, "utf8"));
      return `ws://${host}:${port}`;
    } catch {
      return null;
    }
  });
  const socket = new WebSocket(`${address}/session`);
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
  const wire = protocol((text) => socket.send(text));
  socket.onmessage = (event) => wire.receive(event.data);
  const { capabilities } = await wire.call("session.new", { capabilities: {} });
  const run = async (context, expression) => {
    const reply = await wire.call("script.evaluate", {
      expression: `(async () => JSON.stringify(await (${expression})))()`,
      target: { context }, awaitPromise: true, userActivation: true });
    if (reply.type !== "success") throw new Error(JSON.stringify(reply));
    return reply.result.value === undefined ? undefined : JSON.parse(reply.result.value);
  };
  const click = (page, x, y, button) => wire.call("input.performActions", { context: page.context, actions: [{
    type: "pointer", id: "mouse", actions: [{ type: "pointerMove", x: Math.round(x), y: Math.round(y) },
      { type: "pointerDown", button }, { type: "pointerUp", button }] }] });
  const windows = async () => (await wire.call("browsingContext.getTree", { "moz:scope": "chrome" }))
    .contexts.filter((context) => context.url.endsWith("browser.xhtml")).map((context) => context.context);
  const chromeWindow = async () => (await wire.call("browsingContext.getTree", { "moz:scope": "chrome" }))
    .contexts.find((context) => context.url.endsWith("browser.xhtml")).context;
  const onTab = async (page, action) => run(await chromeWindow(), `(() => {
    const tab = gBrowser.tabs.find((tab) => tab.linkedPanel === ${JSON.stringify(page.panel)});
    ${action};
    return true;
  })()`);
  return {
    name: "firefox",
    version: async () => `Firefox/${capabilities.browserVersion}`,
    async install(path) {
      await wire.call("webExtension.install", { extensionData: { type: "path", path } });
      return `moz-extension://${FIREFOX_ORIGIN}`;
    },
    async open(url) {
      if (url.startsWith("moz-extension:")) {
        const listed = async () => (await wire.call("browsingContext.getTree")).contexts
          .filter((context) => context.url.startsWith(url)).map((context) => context.context);
        const open = new Set(await listed());
        const panel = await run(await chromeWindow(), `(() => {
          const tab = gBrowser.addTrustedTab(${JSON.stringify(url)});
          gBrowser.selectedTab = tab;
          return tab.linkedPanel;
        })()`);
        const context = await until(url, async () => (await listed()).find((context) => !open.has(context)));
        return { context, panel };
      }
      const { context } = await wire.call("browsingContext.create", { type: "tab" });
      await wire.call("browsingContext.activate", { context });
      await wire.call("browsingContext.navigate", { context, url, wait: "none" });
      return { context };
    },
    async find(prefix) {
      const { contexts } = await wire.call("browsingContext.getTree");
      const found = contexts.find((context) => context.url.startsWith(prefix));
      return found ? { context: found.context } : null;
    },
    activate: async (page) => (page.panel ? onTab(page, "gBrowser.selectedTab = tab")
      : wire.call("browsingContext.activate", { context: page.context })),
    close: async (page) => (page.panel ? onTab(page, "gBrowser.removeTab(tab)")
      : wire.call("browsingContext.close", { context: page.context })),
    evaluate: (page, expression) => run(page.context, expression),
    screenshot: async (page) => (await wire.call("browsingContext.captureScreenshot", { context: page.context })).data,
    async mouse(page, x, y, wheel) {
      if (!wheel) return click(page, x, y, 0);
      await wire.call("input.performActions", { context: page.context, actions: [{ type: "pointer", id: "mouse",
        actions: [{ type: "pointerMove", x: Math.round(x), y: Math.round(y) }] }] });
      return wire.call("input.performActions", { context: page.context, actions: [{ type: "wheel", id: "wheel",
        actions: [{ type: "scroll", x: Math.round(x), y: Math.round(y), deltaX: 0, deltaY: Math.round(wheel) }] }] });
    },
    drag: (page, from, to, steps = 20) => wire.call("input.performActions", { context: page.context, actions: [{ type: "pointer", id: "mouse",
      actions: [{ type: "pointerMove", x: Math.round(from.x), y: Math.round(from.y) }, { type: "pointerDown", button: 0 },
        ...between(from, to, steps).map(({ x, y }) => ({ type: "pointerMove", x: Math.round(x), y: Math.round(y), duration: 16 })),
        { type: "pointerUp", button: 0 }] }] }),
    hover: (page, x, y) => wire.call("input.performActions", { context: page.context, actions: [{ type: "pointer", id: "mouse",
      actions: [{ type: "pointerMove", x: Math.round(x), y: Math.round(y) }] }] }),
    tab: (page) => wire.call("input.performActions", { context: page.context, actions: [{ type: "key", id: "keys",
      actions: [{ type: "keyDown", value: "\uE004" }, { type: "keyUp", value: "\uE004" }] }] }),
    type: (page, text) => wire.call("input.performActions", { context: page.context, actions: [{ type: "key", id: "keys",
      actions: [...text].flatMap((value) => [{ type: "keyDown", value }, { type: "keyUp", value }]) }] },
      {}, 40_000 + text.length * 1000),
    async allowPrivate() {
      await run(await chromeWindow(), `(async () => {
        const { ExtensionPermissions } = ChromeUtils.importESModule("resource://gre/modules/ExtensionPermissions.sys.mjs");
        await ExtensionPermissions.add(${JSON.stringify(FIREFOX_ID)},
          { permissions: ["internal:privateBrowsingAllowed"], origins: [] });
        return true;
      })()`);
    },
    async openPrivate(url) {
      await run(await chromeWindow(), `(() => { OpenBrowserWindow({ private: true }); return true; })()`);
      const shell = await until("a private window", async () => {
        for (const context of await windows()) {
          const ready = await run(context, `PrivateBrowsingUtils.isWindowPrivate(window)
            && gBrowserInit.delayedStartupFinished`).catch(() => false);
          if (ready) return context;
        }
        return null;
      });
      await run(shell, `(() => { gBrowser.selectedBrowser.fixupAndLoadURIString(${JSON.stringify(url)},
        { triggeringPrincipal: Services.scriptSecurityManager.createNullPrincipal({ privateBrowsingId: 1 }) });
        return true; })()`);
      const { context } = await until(url, async () => (await wire.call("browsingContext.getTree")).contexts
        .find((context) => context.url.startsWith(url)));
      return { context, shell };
    },
    async answerPermission(accept) {
      const shell = await chromeWindow();
      await until("the permission question", () => run(shell, `(() => {
        const { panel } = PopupNotifications;
        if (panel.state === "open" && panel.querySelector("popupnotification")) return true;
        window.focus();
        if (panel.state === "closed") PopupNotifications.getNotification("addon-webext-permissions", gBrowser.selectedBrowser)?.reshow();
        return false;
      })()`));
      await sleep(1500);
      return run(shell, `(() => {
        const question = PopupNotifications.panel.querySelector("popupnotification");
        const text = question.textContent;
        question.${accept ? "button" : "secondaryButton"}.click();
        return text;
      })()`);
    },
    async chooseFromMenu(page, label, x = 20, y = 20) {
      const shell = page.shell ?? await chromeWindow();
      let labels = {};
      await run(shell, "(window.focus(), true)");
      return until(`menu item ${label}`, async () => {
        if (labels.state !== "open" && labels.state !== "showing") await click(page, x, y, 2);
        return run(shell, `(() => {
        const menu = document.getElementById("contentAreaContextMenu");
        const items = [...menu.querySelectorAll("menuitem")].filter((item) => !item.hidden);
        const item = items.find((item) => item.label === ${JSON.stringify(label)});
        if (!item || menu.state !== "open") return { state: menu.state, labels: items.map((item) => item.label) };
        menu.activateItem(item);
        return { chosen: true };
      })()`).then((seen) => { labels = seen; return seen.chosen; });
      }, 15_000)
        .catch((error) => { throw new Error(`${error.message} ${JSON.stringify(labels)}`); });
    },
    async quit() {
      await wire.call("browser.close").catch(() => {});
      await exited(child);
    },
    kill: () => stop(child),
  };
}

export async function launch(name, profile, binary = BROWSERS[name][process.platform]) {
  return (name === "firefox" ? firefox : chromium)(profile, binary);
}

export const STATE = `(() => {
  const root = document.querySelector("graphshell-view, graphshell-tree");
  const texts = [];
  const walk = (node) => {
    if (!node) return;
    for (const key of ["label", "text", "name", "value"]) {
      if (typeof node[key] === "string" && node[key].trim()) texts.push(node[key].trim());
    }
    (node.children || []).forEach(walk);
  };
  try { walk(globalThis.graphshellSemanticTree?.()); } catch {}
  return { role: globalThis.graphshellViewRole ?? null, dataset: root ? { ...root.dataset } : {}, texts,
    errors: [...(globalThis.graphshellGateFailures ?? []), ...(globalThis.graphshellErrors ?? [])] };
})()`;

export const TEXT = `[document.querySelector("graphshell-view, graphshell-tree")?.innerText,
  ...[...document.querySelectorAll('[role="group"][aria-label]')].map((node) => node.getAttribute("aria-label"))].join("\\n")`;
const press = (label) => `(() => {
  const name = (node) => (node.getAttribute("aria-label") || node.textContent).trim();
  const node = [...document.querySelectorAll('button, [role="button"], a')].find((node) => [name(node), name(node).split(": ").at(-1)]
    .some((name) => name.startsWith(${JSON.stringify(label)})));
  node?.click();
  return Boolean(node);
})()`;
const FIELD = `(() => { const r = document.querySelector('[role="combobox"][aria-label="Address or graph search"]')?.getBoundingClientRect();
  return r && { x: r.x + 12, y: r.y + r.height / 2 }; })()`;

export const click = (browser, page, label) =>
  until(`button ${label}`, () => browser.evaluate(page, press(label)), 30_000);
export const shows = (browser, page, text) =>
  until(`"${text}"`, async () => (await browser.evaluate(page, TEXT)).includes(text), 45_000);

export async function openWorkspace(browser, packagePath) {
  const origin = await browser.install(resolve(packagePath));
  const graph = await browser.open(`${origin}/graph.html`);
  await until("the workspace", async () => {
    const state = await browser.evaluate(graph, STATE).catch(() => null);
    if (state?.errors.length) throw new Error(JSON.stringify(state.errors));
    return state?.role === "writer" && state.dataset.ready === "true";
  }, 90_000);
  await browser.activate(graph);
  return graph;
}

export async function enter(browser, graph, text, choice) {
  if (!(await browser.evaluate(graph, FIELD))) await click(browser, graph, "Search document graph");
  const field = await until("the address field", () => browser.evaluate(graph, FIELD));
  await browser.mouse(graph, field.x, field.y);
  const started = performance.now();
  await browser.type(graph, text);
  const each = (performance.now() - started) / text.length;
  if (each > 50) console.log(`typing took ${Math.round(each)} ms a letter for ${text.length} letters`);
  await click(browser, graph, choice);
}
