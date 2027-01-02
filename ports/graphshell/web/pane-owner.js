import { channel, deliver, validInput, validSize } from "./pane-channel.js";
import { paneAccess } from "./pane-access.js";
import { paneSurface } from "./pane-surface.js";

export function attachWindows(root, module, selection) {
  let active;
  const wake = () => queueMicrotask(() => module.wake_turnstone_pane());
  root.turnstonePane = raw => {
    const request = JSON.parse(raw);
    if (request.action === "open") {
      if (active) return "{}";
      active = detach(root, module, selection, request, wake);
      return JSON.stringify({ accepted: !!active });
    }
    if (!active || request.token !== active.token) return "{}";
    if (request.action === "poll") return JSON.stringify(active.poll(request.payload));
    if (request.action === "stop") {
      active.stop(false);
      active = null;
    }
    return "{}";
  };
  return () => {
    delete root.turnstonePane;
    active?.stop(true);
    active = null;
  };
}

function detach(root, module, selection, request, wake) {
  const canvas = root.querySelector("#gs-graphshell-canvas");
  if (!canvas) return null;
  const url = new URL("./turnstone-pane.html", import.meta.url);
  url.search = location.search;
  let popup;
  try {
    popup = window.open(url.href, "_blank", "popup,width=820,height=680");
  } catch {
    return null;
  }
  if (!popup || popup.closed) return null;
  const { token, payload: pane } = request;
  let state = "opening";
  let socket;
  let surface;
  let access;
  let needsCheckpoint = true;
  let received = 0;
  let applied = 0;
  let saved = 0;
  let settled = false;
  const generation = () => surface?.generation;
  // Detect a stalled handoff, not a slow but advancing one. The receiver
  // document, viewport mount and first frame each get one bounded wait.
  let startup;
  function watchProgress() {
    clearTimeout(startup);
    startup = setTimeout(() => finish("fallback"), 12000);
  }
  watchProgress();
  const closed = setInterval(() => {
    if (popup.closed) finish("return");
  }, 250);
  const listeners = new AbortController();
  let frame;

  function followPopup() {
    if (state !== "active" || !document.hidden || popup.closed || frame !== undefined) return;
    try {
      frame = popup.requestAnimationFrame(() => {
        frame = undefined;
        if (state !== "active" || !document.hidden) return;
        module.wake_turnstone_pane();
        followPopup();
      });
    } catch {
      finish("return");
    }
  }

  document.addEventListener("visibilitychange", followPopup, { signal: listeners.signal });

  function finish(next) {
    if (state === "closed" || state === "return" || state === "fallback") return;
    state = next;
    wake();
  }

  function sendFrame(bitmap, revision) {
    if (state !== "active") return bitmap.close();
    socket.send("frame", { bitmap, revision }, [bitmap]);
    access.update(socket.send);
    clearTimeout(startup);
  }

  function receive(kind, body) {
    if (state !== "opening" && state !== "active") return;
    if (kind === "return") return finish("return");
    if (kind === "failure") return finish("fallback");
    if (kind === "ready" && state === "opening" && validSize(body)) {
      try {
        watchProgress();
        surface = paneSurface(root, module, token, body, sendFrame, wake,
          () => finish("fallback"), watchProgress);
        access = paneAccess(surface.host);
        state = "active";
        followPopup();
        wake();
      } catch {
        finish("fallback");
      }
      return;
    }
    if (state !== "active") return;
    if (kind === "resize" && validSize(body)) {
      surface.resize(body);
      return;
    }
    if (kind === "painted") {
      surface.painted(body);
      return;
    }
    if (kind !== "input" || !Number.isSafeInteger(body?.id) || body.id !== received + 1) return;
    received++;
    const { id, input, revision } = body;
    if (revision !== generation() || !validInput(input) || !surface.visible() ||
        (input.type === "access" && !access.act(input))) {
      socket.send("refused", { id });
      return;
    }
    if (input.type !== "access") deliver(surface.canvas, surface.viewport, input);
    applied = id;
    if (input.type !== "pointermove" || input.buttons) {
      needsCheckpoint = true;
      settled = false;
    }
    wake();
  }

  window.addEventListener("message", function opened(event) {
    if (event.source !== popup || event.origin !== location.origin ||
        event.data !== "turnstone.pane.ready" || socket || state !== "opening") return;
    window.removeEventListener("message", opened);
    const { port1, port2 } = new MessageChannel();
    socket = channel(port1, token, receive);
    popup.postMessage({ kind: "turnstone.pane.open", token, pane, selection }, location.origin, [port2]);
  }, { signal: listeners.signal });

  return {
    token,
    poll(payload) {
      if (popup.closed) finish("return");
      if (state === "active") {
        surface.observe(payload);
        if (payload.draft) {
          socket.send("draft", payload.draft);
          needsCheckpoint = true;
        }
        if (payload.checkpoint && settled) {
          saved = applied;
          socket.send("checkpoint", { id: saved, checkpoint: payload.checkpoint });
          needsCheckpoint = false;
        }
        if (!settled) {
          settled = true;
          wake();
        }
      }
      return { state, checkpoint: needsCheckpoint, viewport: surface?.viewport };
    },
    stop(orphaned) {
      state = "closed";
      clearTimeout(startup);
      clearInterval(closed);
      listeners.abort();
      surface?.stop();
      access?.stop();
      socket?.send(orphaned ? "orphaned" : "returned", { applied, saved });
      socket?.close();
      if (!orphaned && !popup.closed) popup.close();
    },
  };
}
