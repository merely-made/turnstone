import init, { check, file_name as fileName } from "./clip_page.js";

const MAX_BYTES = 2 * 1024 * 1024;
const node = (id) => document.getElementById(id);

async function limited(response) {
  const parts = [];
  let size = 0;
  for (const reader = response.body.getReader(); ;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_BYTES) {
      await reader.cancel();
      throw new Error("The file is too large to be a clip.");
    }
    parts.push(value);
  }
  return new Uint8Array(await new Blob(parts).arrayBuffer());
}

async function show() {
  node("clip").hidden = true;
  node("about").hidden = true;
  node("status").dataset.state = "";
  node("status").textContent = "Checking this clip…";
  const link = location.href;
  try {
    await init();
    const name = fileName(link);
    if (!name) throw new Error("This link does not name a signed clip.");
    const response = await fetch(name, { credentials: "omit", redirect: "error", referrerPolicy: "no-referrer" });
    if (!response.ok) throw new Error("This site does not have the clip.");
    const clip = JSON.parse(check(link, await limited(response)));
    if (link !== location.href) return;
    document.title = clip.title ?? "Signed clip";
    node("title").textContent = clip.title ?? "Signed clip";
    const source = node("source");
    source.textContent = clip.source;
    if (clip.source_opens) source.href = clip.source; else source.removeAttribute("href");
    node("body").innerHTML = clip.html;
    node("address").value = clip.address;
    node("status").textContent = clip.newer
      ? "Checked: this clip is unchanged since it was signed. Its publisher has signed a newer one."
      : "Checked: this clip is unchanged since it was signed. A newer one may exist.";
    node("clip").hidden = false;
    node("about").hidden = false;
  } catch (error) {
    node("status").dataset.state = "failed";
    node("status").textContent = `Not shown. ${error?.message ?? error}`;
  }
}

addEventListener("hashchange", show);
show();
