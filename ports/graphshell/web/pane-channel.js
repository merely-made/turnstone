const pointer = new Set(["pointerdown", "pointermove", "pointerup", "pointercancel"]);
const keys = new Set(["keydown", "keyup"]);
const composition = new Set(["compositionstart", "compositionupdate", "compositionend"]);
const modifiers = ["shiftKey", "altKey", "ctrlKey", "metaKey"];
const unit = n => Number.isFinite(n) && n >= 0 && n < 1;
const dimension = n => Number.isSafeInteger(n) && n > 0 && n <= 32768;

export function validSize(size) {
  return dimension(size?.width) && dimension(size?.height);
}

export function inputFor(event, canvas) {
  const packet = { type: event.type };
  if (composition.has(event.type)) return { ...packet, data: event.data ?? "" };
  for (const name of modifiers) packet[name] = !!event[name];
  if (keys.has(event.type)) {
    return { ...packet, code: event.code, key: event.key, repeat: event.repeat };
  }
  const box = canvas.getBoundingClientRect();
  packet.x = Math.max(0, Math.min(0.999999, (event.clientX - box.left) / box.width));
  packet.y = Math.max(0, Math.min(0.999999, (event.clientY - box.top) / box.height));
  if (event.type === "wheel") {
    return { ...packet, deltaX: event.deltaX, deltaY: event.deltaY, deltaMode: event.deltaMode };
  }
  return { ...packet, button: event.button, buttons: event.buttons, pointerId: event.pointerId,
    pointerType: event.pointerType };
}

export function validInput(input) {
  if (!input || typeof input !== "object") return false;
  if (input.type === "access") {
    return typeof input.node === "string" && /^[0-9]{1,20}$/.test(input.node) &&
      Number.isSafeInteger(input.version) && input.version > 0 && ["click", "focus"].includes(input.action);
  }
  if (composition.has(input.type)) return typeof input.data === "string" && input.data.length <= 65536;
  if (modifiers.some(name => typeof input[name] !== "boolean")) return false;
  if (keys.has(input.type)) {
    return typeof input.key === "string" && input.key.length <= 128 &&
      typeof input.code === "string" && input.code.length <= 64 && typeof input.repeat === "boolean";
  }
  if (!unit(input.x) || !unit(input.y)) return false;
  if (input.type === "wheel") {
    return [0, 1, 2].includes(input.deltaMode) &&
      [input.deltaX, input.deltaY].every(n => Number.isFinite(n) && Math.abs(n) <= 1e6);
  }
  return pointer.has(input.type) && [-1, 0, 1, 2].includes(input.button) &&
    Number.isInteger(input.buttons) && input.buttons >= 0 && input.buttons <= 31 &&
    Number.isInteger(input.pointerId) && input.pointerId >= 0 && input.pointerId <= 0x3fffffff &&
    ["mouse", "touch", "pen"].includes(input.pointerType);
}

export function deliver(canvas, viewport, input) {
  const rect = canvas.getBoundingClientRect();
  const init = { cancelable: true, bubbles: false };
  for (const name of modifiers) init[name] = input[name];
  let event;
  if (keys.has(input.type)) {
    event = new KeyboardEvent(input.type, { ...init, key: input.key, code: input.code, repeat: input.repeat });
  } else if (composition.has(input.type)) {
    event = new CompositionEvent(input.type, { ...init, data: input.data });
  } else {
    init.clientX = Math.floor(rect.left + input.x * viewport.width);
    init.clientY = Math.floor(rect.top + input.y * viewport.height);
    if (input.type === "wheel") {
      event = new WheelEvent(input.type, { ...init, deltaX: input.deltaX, deltaY: input.deltaY,
        deltaMode: input.deltaMode });
    } else {
      event = new PointerEvent(input.type, { ...init, pointerType: input.pointerType,
        button: input.button, buttons: input.buttons, pointerId: input.pointerId + 0x40000000 });
    }
  }
  canvas.dispatchEvent(event);
}

export function channel(port, token, receive) {
  let sent = 0;
  let received = 0;
  let live = true;
  port.onmessage = ({ data }) => {
    if (!live || data?.token !== token || !Number.isSafeInteger(data.sequence) ||
        data.sequence !== received + 1 || typeof data.kind !== "string") {
      data?.payload?.bitmap?.close?.();
      return;
    }
    received++;
    receive(data.kind, data.payload);
  };
  return {
    send(kind, payload, transfer = []) {
      if (live) port.postMessage({ token, kind, sequence: ++sent, payload }, transfer);
    },
    close() {
      live = false;
      port.close();
    },
  };
}

export const writerKey = "turnstone.local.writer.v1";
export const profileKey = "turnstone.profile.v1";

export async function withWriter(locks, currentProfile, host, takeover, start) {
  if (!locks) throw new Error("This browser cannot lock the local profile for writing.");
  return locks.request(writerKey, { ifAvailable: true, mode: "exclusive" }, async lock => {
    if (!lock) throw new Error("Your Mere is already open in another tab.");
    if (takeover) {
      if (!takeover.profile || currentProfile() !== takeover.profile) {
        throw new Error("The local profile changed. The detached view cannot take over.");
      }
      if (takeover.application !== host.id || takeover.revision !== String(host.revision) ||
          takeover.entry !== host.entry || !takeover.checkpoint) {
        throw new Error("The detached view belongs to another application revision.");
      }
      await host.reconcile_pane(takeover.profile, JSON.stringify(takeover.checkpoint));
      if (currentProfile() !== takeover.profile) throw new Error("The local profile changed.");
    }
    return start();
  });
}
