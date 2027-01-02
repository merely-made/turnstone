// File handles and read witnesses belong to this mounted workspace only.
// Opening imports an inert copy; a local save never writes through to disk.
const kinds = {
  note: { description: "Markdown note", accept: { "text/plain": [".md", ".txt", ".markdown"] } },
  lua: { description: "Lua source", accept: { "text/plain": [".lua"] } },
};
const equal = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);
const conflict = () => new Error("File changed outside Turnstone. Reopen it or export a different copy.");

function chooseFile(doc, type) {
  return new Promise((resolve, reject) => {
    const input = doc.createElement("input");
    input.type = "file";
    input.accept = type.accept["text/plain"].join(",");
    input.onchange = () => resolve(input.files[0]);
    input.oncancel = () => reject(new DOMException("File selection cancelled", "AbortError"));
    input.click();
  });
}

async function read(file, limit) {
  if (!file || file.size > limit) throw new Error("File is too large for this editor.");
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (bytes.length !== file.size) throw conflict();
  return { bytes, modified: file.lastModified, name: file.name };
}

async function check(handle, before) {
  const file = await handle.getFile();
  if (file.size !== before.bytes.length) throw conflict();
  const current = await read(file, file.size);
  if (before.modified !== current.modified || before.name !== current.name ||
      !equal(before.bytes, current.bytes)) throw conflict();
}

async function write(handle, before, bytes) {
  await check(handle, before);
  const writer = await handle.createWritable({ mode: "exclusive" });
  try {
    // An editor may have saved while the permission dialog was open.
    await check(handle, before);
    await writer.write(bytes);
    await check(handle, before);
  } catch (error) {
    await writer.abort().catch(() => {});
    throw error;
  }
  await writer.close();
  const after = await read(await handle.getFile(), bytes.length);
  if (!equal(bytes, after.bytes)) throw new Error("Save could not be verified. Check the file before retrying.");
  return after;
}

export function personalFiles(host = window) {
  const chosen = new Map();
  let busy = false;
  async function perform({ action, kind, id, name, source }) {
    const type = kinds[kind];
    if (!type || !id) throw new Error("Missing file owner");
    const key = JSON.stringify([kind, id]);
    const limit = kind === "lua" ? 65536 : 512 * 1024;
    if (action === "open") {
      const [handle] = host.showOpenFilePicker
        ? await host.showOpenFilePicker({ types: [type], multiple: false }) : [];
      const file = handle ? await handle.getFile() : await chooseFile(host.document, type);
      const before = await read(file, limit);
      const text = new TextDecoder("utf-8", { fatal: true }).decode(before.bytes);
      if (text.includes("\0")) throw new Error("Choose a UTF-8 text file.");
      const writable = !!handle?.createWritable;
      if (writable) chosen.set(key, { handle, before });
      return { name: file.name, source: text, writable };
    }
    if (typeof source !== "string" || !["export", "save"].includes(action)) {
      throw new Error("Unknown file action");
    }
    const bytes = new TextEncoder().encode(source);
    if (bytes.length > limit) throw new Error("File is too large for this editor.");
    let binding = chosen.get(key);
    if (action === "export") {
      const suffix = kind === "lua" ? ".lua" : ".md";
      const suggestedName = (name.replace(/[\\/:*?"<>|\x00-\x1f]/g, "_").slice(0, 120) || "Copy") + suffix;
      if (!host.showSaveFilePicker) {
        const a = host.document.createElement("a");
        a.download = suggestedName;
        a.href = URL.createObjectURL(new Blob([bytes], { type: "text/plain;charset=utf-8" }));
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 10000);
        return { name: suggestedName, download: true };
      }
      const handle = await host.showSaveFilePicker({ suggestedName, types: [type] });
      // Save As must not silently override the original conflict witness.
      if (!binding || !(await handle.isSameEntry(binding.handle))) {
        binding = { handle, before: await read(await handle.getFile(), limit) };
      }
    }
    if (!binding) throw new Error("Reopen this file to save back to it.");
    const { handle, before } = binding;
    const after = await write(handle, before, bytes);
    chosen.set(key, { handle, before: after });
    return { name: after.name, writable: true };
  }
  return async payload => {
    if (busy) throw new Error("Finish the current file operation.");
    busy = true;
    try {
      return JSON.stringify(await perform(JSON.parse(payload)));
    } finally {
      busy = false;
    }
  };
}
