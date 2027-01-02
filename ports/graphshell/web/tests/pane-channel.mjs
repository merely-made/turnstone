import { test } from "node:test";
import assert from "node:assert/strict";
import { channel, deliver, inputFor, validInput, withWriter, writerKey } from "../pane-channel.js";
import { paneSurface } from "../pane-surface.js";
import { attachWindows } from "../pane-owner.js";

test("a pane channel rejects stale sessions, gaps and replays, including after return", () => {
  const messages = [];
  const port = { close() {}, postMessage: x => messages.push(x) };
  const calls = [];
  const socket = channel(port, "open", (kind, body) => calls.push([kind, body]));
  const receive = (sequence, token = "open") =>
    port.onmessage({ data: { sequence, token, kind: "input", payload: sequence } });
  receive(1, "closed");
  receive(2);
  receive(1);
  receive(1);
  receive(2);
  receive(3.5);
  socket.send("painted", 4);
  socket.close();
  receive(3);
  socket.send("painted", 5);
  assert.deepEqual(calls, [["input", 1], ["input", 2]]);
  assert.deepEqual(messages, [{ token: "open", sequence: 1, kind: "painted", payload: 4 }]);
});

test("only normalized, bounded inputs cross the pane boundary", () => {
  const canvas = { getBoundingClientRect: () => ({ left: 3, top: 10, width: 82, height: 48 }) };
  const pointer = inputFor({ type: "pointerdown", clientX: 44, clientY: 22,
    pointerId: 7, button: 0, buttons: 1, pointerType: "mouse" }, canvas);
  assert.equal(pointer.x, 0.5);
  assert.equal(pointer.y, 0.25);
  assert.ok(validInput(pointer));
  for (const overwrite of [
    { type: "message" }, { x: -1 }, { x: 1 }, { y: NaN }, { y: Infinity }, { pointerId: -1 },
    { button: 32 }, { pointerType: "plugin" }, { buttons: 64 }, { shiftKey: "yes" },
  ]) assert.equal(validInput({ ...pointer, ...overwrite }), false);
  const key = inputFor({ type: "keydown", code: "KeyW", key: "w", repeat: false }, canvas);
  assert.ok(validInput(key));
  assert.equal(validInput({ ...key, key: "x".repeat(129) }), false);
  const wheel = inputFor({ type: "wheel", clientX: 40, clientY: 50,
    deltaX: 0, deltaY: -1, deltaMode: 0 }, canvas);
  assert.ok(validInput(wheel));
  assert.equal(validInput({ ...wheel, deltaY: Infinity }), false);
  assert.ok(validInput({ type: "compositionend", data: "é" }));
  assert.equal(validInput({ type: "compositionend", data: "x".repeat(65537) }), false);
});

test("only the original writer or a reconciled successor can run", async () => {
  let held = false;
  let profile = "current";
  const locks = {
    async request(name, options, grant) {
      assert.equal(name, writerKey);
      assert.deepEqual(options, { mode: "exclusive", ifAvailable: true });
      if (held) return grant(null);
      held = true;
      try { return await grant({ name }); }
      finally { held = false; }
    },
  };
  const checkpoint = { session: "session", tile: "2", epoch: "1" };
  const takeover = { profile, application: "turnstone", revision: "4", entry: "default", checkpoint };
  let reconciled = 0;
  const host = {
    id: "turnstone", revision: 4, entry: "default",
    async reconcile_pane(savedProfile, saved) {
      assert.ok(held);
      assert.equal(savedProfile, profile);
      const pane = JSON.parse(saved);
      if (pane.session !== checkpoint.session) throw new Error("session changed");
      if (pane.epoch !== checkpoint.epoch) profile = "other";
      reconciled++;
    },
  };
  const writer = (claim, enter) => withWriter(locks, () => profile, host, claim, enter);
  const closed = Promise.withResolvers();
  const owner = writer(null, () => closed.promise);
  await assert.rejects(writer(takeover, assert.fail), /already open/);
  closed.resolve();
  await owner;
  for (const bad of [{ application: "" }, { revision: "5" }, { entry: "other" }, { checkpoint: null }]) {
    await assert.rejects(writer({ ...takeover, ...bad }, assert.fail), /application revision/);
  }
  await assert.rejects(writer({ ...takeover, profile: "stale" }, assert.fail), /changed/);
  await assert.rejects(writer({ ...takeover, checkpoint: { session: "stale" } }, assert.fail), /session changed/);
  assert.equal(reconciled, 0);
  assert.equal(await writer(takeover, () => held && reconciled === 1 && "mounted"), "mounted");
  await assert.rejects(writer({ ...takeover, checkpoint: { ...checkpoint, epoch: "2" } }, assert.fail), /profile changed/);
  await assert.rejects(withWriter(null, () => profile, host, null, assert.fail), /cannot lock/);
});

test("the mounted viewport draws into a separate canvas and rejects frames for its previous extent", async t => {
  const primary = { style: { width: "100%", height: "100%" } };
  let holder;
  let secondary;
  const root = { append(child) { holder = child; } };
  const frames = [];
  const draws = [];
  let copies = 0;
  const module = {
    async mount_turnstone_viewport(token, target) {
      assert.equal(token, "lease");
      assert.notEqual(target, primary);
      secondary = target;
    },
    draw_turnstone_viewport(token) {
      assert.equal(token, "lease");
      draws.push({ ...secondary.style });
      return true;
    },
  };
  globalThis.document = {
    createElement() {
      return { style: {}, dataset: {}, setAttribute() {}, addEventListener() {}, append() {},
        remove() { this.removed = true; } };
    },
  };
  globalThis.window = { devicePixelRatio: 2 };
  globalThis.createImageBitmap = async (...args) => {
    assert.deepEqual(args, [secondary]);
    return { id: ++copies, close() {} };
  };
  t.after(() => {
    delete globalThis.window;
    delete globalThis.document;
    delete globalThis.createImageBitmap;
  });
  const size = { width: 420, height: 329 };
  const next = { width: 810, height: 620 };
  const view = paneSurface(root, module, "lease", size,
    (frame, revision) => frames.push({ id: frame.id, revision }), () => {}, assert.fail);
  await Promise.resolve();
  view.observe({ viewport: size });
  await new Promise(setImmediate);
  assert.equal(view.visible(), false);
  view.painted(1);
  assert.ok(view.visible());
  view.resize(next);
  view.painted(1);
  view.observe({ viewport: size });
  assert.equal(view.visible(), false);
  view.observe({ viewport: next });
  await new Promise(setImmediate);
  view.painted(2);
  assert.ok(view.visible());
  assert.deepEqual(draws, [{ width: "420px", height: "329px" }, { width: "810px", height: "620px" }]);
  assert.deepEqual(frames, [{ id: 1, revision: 1 }, { id: 2, revision: 2 }]);
  assert.deepEqual(primary.style, { width: "100%", height: "100%" });
  view.stop();
  assert.ok(holder.removed);
  assert.equal(view.visible(), false);
});

test("popup refusal returns immediately to the floating fallback without a writer", t => {
  const root = { querySelector: () => ({}) };
  const release = attachWindows(root, { wake_turnstone_pane: assert.fail }, {});
  globalThis.location = { search: "?render_backend=webgl2" };
  globalThis.window = { open: () => null };
  t.after(() => { delete globalThis.window; delete globalThis.location; });
  const open = () => JSON.parse(root.turnstonePane(JSON.stringify({ action: "open", token: "abc" })));
  assert.deepEqual(open(), { accepted: false });
  globalThis.window.open = () => { throw new Error("blocked"); };
  assert.deepEqual(open(), { accepted: false });
  release();
  assert.ok(!root.turnstonePane);
});

test("only the opened same-origin popup gets a port; returning it revokes the binding", async t => {
  const root = { querySelector: () => ({}) };
  const origin = "https://mer3ly.net";
  const popup = {
    closed: false, close() { this.closed = true; },
    postMessage(hello, target, [port]) {
      assert.equal(target, origin);
      assert.equal(hello.pane.tile, "12");
      this.port = port;
    },
  };
  globalThis.location = { search: "", origin };
  globalThis.window = Object.assign(new EventTarget(), { open: () => popup });
  globalThis.document = new EventTarget();
  const awake = Promise.withResolvers();
  const release = attachWindows(root, { wake_turnstone_pane: awake.resolve }, {});
  t.after(() => {
    release();
    popup.port?.close();
    delete globalThis.location;
    delete globalThis.window;
    delete globalThis.document;
  });
  const call = (action, token = "token") =>
    JSON.parse(root.turnstonePane(JSON.stringify({ action, token, payload: { tile: "12" } })));
  const greet = (source, origin) => window.dispatchEvent(Object.assign(new Event("message"),
    { data: "turnstone.pane.ready", source, origin }));
  assert.ok(call("open").accepted);
  assert.equal(call("poll").state, "opening");
  greet({}, origin);
  greet(popup, "https://example.com");
  assert.equal(popup.port, undefined);
  greet(popup, origin);
  assert.ok(popup.port);
  call("stop", "stale");
  assert.equal(popup.closed, false);
  popup.port.postMessage({ sequence: 1, kind: "return", token: "stale" });
  popup.port.postMessage({ sequence: 1, kind: "return", token: "token" });
  await awake.promise;
  assert.equal(call("poll").state, "return");
  call("stop");
  assert.equal(popup.closed, true);
  assert.deepEqual(call("poll"), {});
});

test("pointer forwarding uses the second viewport coordinates independently of the primary", () => {
  const original = globalThis.PointerEvent;
  const view = { width: 600, height: 360 };
  const canvas = {
    getBoundingClientRect: () => ({ left: 12, top: 21 }),
    dispatchEvent: event => {
      assert.equal(event.clientX, 312);
      assert.equal(event.clientY, 111);
    },
  };
  try {
    globalThis.PointerEvent = class {
      constructor(type, init) { Object.assign(this, init); }
    };
    deliver(canvas, view, { type: "pointerdown", pointerId: 1, x: 0.5, y: 0.25 });
  } finally {
    if (original) globalThis.PointerEvent = original;
    else delete globalThis.PointerEvent;
  }
});

test("the visible popup can advance its hidden owner and input stays on its own viewport",
  { timeout: 3000 }, async t => {
    const origin = "https://mer3ly.net";
    const events = [];
    const messages = [];
    const scheduled = Promise.withResolvers();
    const displayed = Promise.withResolvers();
    const refused = Promise.withResolvers();
    const orphaned = Promise.withResolvers();
    let socket, secondary, frame;
    const primary = { dispatchEvent: assert.fail };
    const root = { querySelector: () => primary, append() {} };
    const popup = {
      closed: false,
      requestAnimationFrame(callback) { frame = callback; scheduled.resolve(); return 7; },
      postMessage({ token }, target, [port]) {
        assert.equal(target, origin);
        socket = channel(port, token, (kind, body) => {
          messages.push({ kind, body });
          if (kind === "frame") displayed.resolve();
          if (kind === "refused") refused.resolve();
          if (kind === "orphaned") orphaned.resolve();
        });
      },
    };
    const original = globalThis.PointerEvent;
    globalThis.location = { search: "", origin };
    globalThis.window = Object.assign(new EventTarget(), { open: () => popup, devicePixelRatio: 1 });
    globalThis.document = Object.assign(new EventTarget(), {
      hidden: true,
      createElement() {
        return { dataset: {}, style: {}, append() {}, setAttribute() {}, addEventListener() {},
          querySelector: () => null, remove() {}, getBoundingClientRect: () => ({ left: 0, top: 0 }),
          dispatchEvent(input) { events.push(input); } };
      },
    });
    globalThis.PointerEvent = class {
      constructor(type, init) { Object.assign(this, { type }, init); }
    };
    globalThis.MutationObserver = class { disconnect() {} };
    globalThis.createImageBitmap = async target => {
      assert.equal(target, secondary);
      return new ArrayBuffer(16);
    };
    let turns = 0;
    const module = {
      draw_turnstone_viewport: () => true,
      async mount_turnstone_viewport(token, target) { secondary = target; },
      wake_turnstone_pane() { turns++; },
    };
    const release = attachWindows(root, module, {});
    t.after(() => {
      release();
      socket?.close();
      delete globalThis.window;
      delete globalThis.document;
      delete globalThis.location;
      delete globalThis.createImageBitmap;
      delete globalThis.MutationObserver;
      if (original) globalThis.PointerEvent = original;
      else delete globalThis.PointerEvent;
    });
    const token = "window";
    // A late receiver must still have time to mount and paint. Polling a
    // stalled receiver, on the other hand, must not renew its deadline.
    const schedule = globalThis.setTimeout;
    const deadlines = [];
    t.mock.method(globalThis, "setTimeout", (fn, ms, ...args) => {
      const id = schedule(fn, ms, ...args);
      if (ms === 12000) deadlines.push(id);
      return id;
    });
    const cancel = t.mock.method(globalThis, "clearTimeout");
    const live = () => deadlines.filter(id =>
      !cancel.mock.calls.some(call => call.arguments[0] === id));
    const call = (action, payload) => JSON.parse(root.turnstonePane(JSON.stringify({ action, token, payload })));
    assert.ok(call("open", { owner: "profile", tile: "6" }).accepted);
    assert.equal(live().length, 1);
    window.dispatchEvent(Object.assign(new Event("message"),
      { data: "turnstone.pane.ready", source: popup, origin }));
    const size = { width: 320, height: 200 };
    socket.send("ready", size);
    await scheduled.promise;
    await Promise.resolve();
    assert.equal(deadlines.length, 3);
    assert.deepEqual(live(), [deadlines[2]]);
    assert.equal(typeof frame, "function");
    const before = turns;
    frame();
    assert.equal(turns, before + 1);
    const { viewport } = call("poll", {});
    assert.deepEqual(viewport, size);
    assert.equal(deadlines.length, 3);
    call("poll", { viewport });
    await displayed.promise;
    assert.deepEqual(live(), []);
    const shown = messages.find(m => m.kind === "frame");
    assert.ok(shown);
    const revision = shown.body.revision;
    const input = inputFor({ type: "pointerdown", clientX: 160, clientY: 116,
      pointerId: 3, pointerType: "mouse", button: 0, buttons: 1 },
      { getBoundingClientRect: () => ({ left: 0, top: 16, ...size }) });
    socket.send("painted", revision);
    socket.send("input", { input, revision: revision - 1, id: 1 });
    socket.send("input", { input, revision, id: 2 });
    socket.send("input", { input, revision, id: 2 });
    await refused.promise;
    await new Promise(setImmediate);
    assert.equal(events.length, 1);
    assert.deepEqual([events[0].clientX, events[0].clientY], [160, 100]);
    assert.ok(messages.some(m => m.kind === "refused" && m.body.id === 1));
    release();
    await orphaned.promise;
    assert.ok(messages.some(m => m.kind === "orphaned"));
    const stopped = turns;
    frame();
    assert.equal(turns, stopped);
  });
