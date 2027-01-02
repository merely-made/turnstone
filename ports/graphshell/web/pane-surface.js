import { validSize } from "./pane-channel.js";

function matches(left, right) {
  return left && right && left.width === right.width && left.height === right.height;
}

export function paneSurface(root, module, token, size, sendFrame, wake, failed, onMounted) {
  if (!globalThis.createImageBitmap || !validSize(size)) {
    throw new Error("This browser cannot present a detached pane.");
  }
  const host = document.createElement("div");
  host.style.cssText = "position:absolute;left:0;top:0;width:0;height:0;overflow:hidden;pointer-events:none;";
  host.setAttribute("aria-hidden", "true");
  const canvas = document.createElement("canvas");
  canvas.dataset.turnstoneViewport = token;
  host.append(canvas);
  root.append(host);
  let viewport;
  let generation = 0;
  let running = true;
  let mounted = false;
  let pending = false;
  let inFlight;
  let published;
  let scale;
  let prepared;

  function layout(next) {
    if (matches(viewport, next) && scale === window.devicePixelRatio) return;
    generation++;
    viewport = next;
    scale = window.devicePixelRatio;
    canvas.style.width = next.width + "px";
    canvas.style.height = next.height + "px";
    wake();
  }

  async function publish() {
    if (!running || !mounted || !pending || inFlight || prepared !== generation) return;
    pending = false;
    const revision = generation;
    inFlight = revision;
    try {
      if (!module.draw_turnstone_viewport(token)) {
        inFlight = undefined;
        if (!document.hidden) wake();
        return;
      }
      const bitmap = await createImageBitmap(canvas);
      if (running && generation === revision) {
        sendFrame(bitmap, revision);
      } else {
        bitmap.close();
        inFlight = undefined;
        publish();
      }
    } catch (error) {
      if (running) {
        console.warn("Turnstone secondary frame failed", String(error));
        failed();
      }
    }
  }

  layout(size);
  canvas.addEventListener("webglcontextlost", () => { if (running) failed(); });
  module.mount_turnstone_viewport(token, canvas).then(() => {
    if (!running) return;
    mounted = true;
    onMounted?.();
    canvas.tabIndex = -1;
    wake();
  }).catch(error => {
    if (running) {
      console.warn("Turnstone secondary viewport failed", String(error));
      failed();
    }
  });

  return {
    canvas,
    host,
    get viewport() { return mounted ? viewport : undefined; },
    get generation() { return generation; },
    visible() { return running && mounted && published === generation && prepared === generation; },
    painted(revision) {
      if (revision !== inFlight) return;
      published = revision;
      inFlight = undefined;
      publish();
    },
    resize: layout,
    observe(payload) {
      if (scale !== window.devicePixelRatio) layout(viewport);
      if (!mounted) return;
      if (!matches(payload.viewport, viewport)) return wake();
      prepared = generation;
      pending = true;
      queueMicrotask(publish);
    },
    stop() {
      running = false;
      host.remove();
    },
  };
}
