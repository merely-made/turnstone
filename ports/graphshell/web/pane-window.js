import { preserveEdits } from "./pane-recovery.js";
import { channel, inputFor, validInput } from "./pane-channel.js";
import { paneControls } from "./pane-access.js";

const surface = document.getElementById("surface");
const context = surface.getContext("2d", { alpha: false });
const status = document.getElementById("status");
const back = document.getElementById("return");
const resume = document.getElementById("takeover");
const recover = document.getElementById("recover");

function connect(hello, port) {
  const { token, pane, selection } = hello;
  const label = pane.title + " · Turnstone";
  document.title = label;
  document.getElementById("title").textContent = pane.title;
  surface.setAttribute("aria-label", label);
  let live = true;
  let revision;
  let checkpoint;
  let draft;
  let submitted = 0;
  const pending = new Map();
  const socket = channel(port, token, receive);
  const mirror = document.getElementById("pane-controls");
  const publish = paneControls(mirror, submit);
  const size = () => ({ width: surface.clientWidth, height: surface.clientHeight });
  const resize = new ResizeObserver(() => socket.send("resize", size()));
  const owner = setInterval(() => {
    if (!window.opener || window.opener.closed) orphaned();
  }, 400);

  function receive(kind, body) {
    if (!live) return;
    if (kind === "orphaned") return orphaned();
    if (kind === "returned") return closePane();
    if (kind === "access") return publish(body);
    if (kind === "frame") {
      const { bitmap } = body;
      try {
        if (surface.width !== bitmap.width) surface.width = bitmap.width;
        if (surface.height !== bitmap.height) surface.height = bitmap.height;
        context.drawImage(bitmap, 0, 0);
        revision = body.revision;
        socket.send("painted", revision);
      } catch {
        socket.send("failure");
      } finally {
        bitmap.close();
      }
      return;
    }
    if (kind === "draft") {
      draft = body;
      status.textContent = "Changes pending";
      return;
    }
    if (kind === "refused") {
      const event = pending.get(body.id);
      if (event) event.refused = true;
      status.textContent = "Input no longer targets this pane.";
      return;
    }
    if (kind === "checkpoint" && body.checkpoint?.session === pane.owner &&
        body.checkpoint.tile === pane.tile && Number.isSafeInteger(body.id) && body.id <= submitted) {
      checkpoint = body.checkpoint;
      draft = null;
      for (const [id, event] of pending) {
        if (!event.refused && id <= body.id) pending.delete(id);
      }
      status.textContent = pending.size ? "Unconfirmed input" : "Connected";
    }
  }

  function forward(event) {
    if (!live || revision === undefined || !event.isTrusted) return;
    if (event.type === "pointerdown") {
      surface.focus();
      surface.setPointerCapture(event.pointerId);
    }
    const input = inputFor(event, surface);
    if (!validInput(input)) return;
    if (event.key === "Tab") return;
    if (event.cancelable) event.preventDefault();
    submit(input);
  }

  function submit(input) {
    if (!live || revision === undefined || !validInput(input)) return;
    const id = ++submitted;
    if (input.type !== "pointermove" && input.type !== "wheel") pending.set(id, input);
    socket.send("input", { input, revision, id });
  }

  function stop() {
    live = false;
    clearInterval(owner);
    resize.disconnect();
    mirror.hidden = true;
    socket.close();
  }

  function closePane() {
    socket.send("return");
    stop();
    window.close();
  }

  function orphaned() {
    if (!live) return;
    stop();
    status.textContent = checkpoint ? "The original tab closed." : "No confirmed workspace save.";
    back.textContent = "Close";
    recover.hidden = !draft && !pending.size;
    resume.hidden = !checkpoint;
    resume.disabled = !recover.hidden;
    if (!recover.hidden) status.textContent += " Save unconfirmed edits before taking over.";
  }

  const copy = document.getElementById("recovery-copy");

  function download(data, name) {
    if (!copy.hasAttribute("href")) {
      copy.download = name;
      copy.href = URL.createObjectURL(data);
      window.addEventListener("pagehide", () => URL.revokeObjectURL(copy.href), { once: true });
    }
    copy.click();
  }

  recover.onclick = async () => {
    if (live || recover.disabled) return;
    recover.disabled = true;
    resume.disabled = true;
    try {
      const saved = await preserveEdits({
        schema: "turnstone.unconfirmed-pane/v1", pane, checkpoint, draft,
        inputs: Array.from(pending, ([id, input]) => ({ id, input })),
      }, window, download);
      status.textContent = saved ? "Unconfirmed edits saved." :
        "Check your download. A copy remains available in this window.";
      resume.disabled = !checkpoint;
    } catch (error) {
      status.textContent = error.name === "AbortError" ? "Save cancelled. Changes still pending." :
        "Edits could not be saved: " + error.message;
    } finally {
      recover.disabled = false;
    }
  };

  resume.onclick = async () => {
    if (live || !checkpoint || resume.disabled) return;
    resume.disabled = true;
    status.textContent = "Checking the saved session…";
    const root = document.getElementById("graphshell");
    const startup = document.getElementById("startup");
    try {
      const { startTurnstone } = await import("./workspace-window.js");
      await startTurnstone(root, startup, selection, {
        ...selection, checkpoint,
        resume() {
          document.getElementById("window").hidden = true;
          copy.hidden = !copy.hasAttribute("href");
          root.hidden = false;
          startup.hidden = false;
        },
      });
    } catch (error) {
      status.textContent = error.message ?? String(error);
      resume.disabled = false;
    }
  };
  back.onclick = closePane;
  window.addEventListener("pagehide", () => {
    if (live) {
      socket.send("return");
      stop();
    }
  }, { once: true });
  surface.addEventListener("contextmenu", e => e.preventDefault());
  for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel", "wheel",
    "keydown", "keyup", "compositionstart", "compositionupdate", "compositionend"]) {
    surface.addEventListener(type, forward, { passive: false });
    if (type.startsWith("key") || type.startsWith("composition")) mirror.addEventListener(type, forward);
  }
  socket.send("ready", size());
  resize.observe(surface);
}

if (window.opener && context) {
  window.addEventListener("message", function initialize(event) {
    if (event.origin !== location.origin || event.source !== window.opener ||
        event.data?.kind !== "turnstone.pane.open" || !event.ports[0]) return;
    window.removeEventListener("message", initialize);
    connect(event.data, event.ports[0]);
  });
  window.opener.postMessage("turnstone.pane.ready", location.origin);
} else {
  status.textContent = "Open a pane from Turnstone’s Panes menu.";
  back.onclick = () => window.close();
}
