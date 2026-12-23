import init, { check, file_name as fileName, kind as kindOf, max_bytes as maxBytes } from "./clip_page.js";

const node = (id) => document.getElementById(id);

async function limited(response, limit) {
  const parts = [];
  let size = 0;
  for (const reader = response.body.getReader(); ;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > limit) {
      await reader.cancel();
      throw new Error("The file is too large.");
    }
    parts.push(value);
  }
  return new Uint8Array(await new Blob(parts).arrayBuffer());
}

async function show() {
  node("clip").hidden = true;
  node("about").hidden = true;
  node("status").dataset.state = "";
  node("status").textContent = "Checking this link…";
  const link = location.href;
  try {
    await init();
    const name = fileName(link);
    if (!name) throw new Error("This link does not name a signed clip or folder.");
    const kind = kindOf(link);
    const response = await fetch(name, { credentials: "omit", redirect: "error", referrerPolicy: "no-referrer" });
    if (!response.ok) throw new Error(`This site does not have the ${kind}.`);
    const clip = JSON.parse(check(link, await limited(response, maxBytes(link))));
    if (link !== location.href) return;
    document.title = clip.title ?? `Signed ${kind}`;
    node("title").textContent = document.title;
    node("from").hidden = !clip.source;
    const source = node("source");
    source.textContent = clip.source;
    if (clip.source_opens) source.href = clip.source; else source.removeAttribute("href");
    node("body").innerHTML = clip.html;
    node("address").value = clip.address;
    node("status").textContent = clip.newer
      ? `Checked: this ${kind} is unchanged since it was signed. Its publisher has signed something newer.`
      : `Checked: this ${kind} is unchanged since it was signed. A newer one may exist.`;
    node("clip").hidden = false;
    node("about").hidden = false;
  } catch (error) {
    node("status").dataset.state = "failed";
    node("status").textContent = `Not shown. ${error?.message ?? error}`;
  }
}

addEventListener("hashchange", show);
show();
