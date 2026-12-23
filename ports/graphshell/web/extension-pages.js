const node = (id) => document.querySelector(id);
const TARGETS_KEY = "graphshell.page.targets.v1";
const extensionApi = globalThis.browser ?? globalThis.chrome;
let send = null;
let offered = null;
let words = null;
let signing = null;

export const pageTargets = () => Number(globalThis.localStorage?.getItem(TARGETS_KEY) || node("#page-targets")?.value || 64);

function plural(count, one, many) {
  return `${count} ${count === 1 ? one : many}`;
}

export async function refreshPages() {
  const status = await send({ type: "page.status" });
  const line = node("#page-status");
  if (!line) return status;
  showWords(status.words);
  const { state } = status;
  const counts = [plural(state.kept, "page kept", "pages kept"), `${status.queued} waiting`];
  if (state.unchanged) counts.push(`${state.unchanged} unchanged`);
  if (state.refused) counts.push(`${state.refused} refused`);
  if (state.discarded) counts.push(`${state.discarded} discarded after a privacy change`);
  line.textContent = counts.join(" · ");
  const last = node("#page-last");
  last.textContent = state.last?.message ?? "";
  last.dataset.state = state.last && !state.last.ok ? "failed" : "ready";
  last.hidden = !state.last;
  const button = node("#page-capture");
  button.disabled = !status.source;
  button.textContent = status.source
    ? `Keep links from ${status.source.title || status.source.url}` : "Keep links from a page";
  showSites(status);
  return status;
}

function showWords(picked) {
  words = picked;
  if (signing?.id !== words?.id) signing = null;
  const bar = node("#words-bar");
  if (!bar) return;
  bar.hidden = !words;
  if (!words) return;
  node("#words-from").textContent = words.title || words.url;
  node("#words-text").textContent = words.text;
  const editing = globalThis.graphshellViewRole !== "follower";
  const asking = signing !== null && !signing.problem;
  node("#words-sign").disabled = !editing || asking;
  node("#words-drop").disabled = asking;
  node("#words-note").textContent = wordsNote(editing, asking);
}

function wordsNote(editing, asking) {
  if (!editing) return "Open the Companion view that edits your graph to sign these words.";
  if (asking) return "Asking this computer to sign them…";
  if (signing) return signing.problem;
  return "This computer signs them with a new key that is tied to none of your profiles. The signed clip is kept in your graph. Nobody else gets it unless you share it.";
}

function signWords() {
  if (!words) return;
  signing = { id: words.id };
  showWords(words);
  document.dispatchEvent(new CustomEvent("graphshell-sign-words", { detail: JSON.stringify(words) }));
}

async function dropWords(id) {
  await send({ type: "page.words.drop", id });
  await refreshPages();
}

function showSites({ sites, source }) {
  offered = source?.site && !sites.includes(source.site) ? source : null;
  const follow = node("#page-follow");
  follow.hidden = !offered;
  follow.textContent = offered ? `Every time on ${new URL(offered.site).host}` : "Every time";
  const list = node("#page-sites");
  list.hidden = sites.length === 0;
  const shown = [...list.children].map((row) => row.dataset.site);
  if (shown.join(" ") === sites.join(" ")) return;
  list.replaceChildren(...sites.map((origin) => {
    const row = document.createElement("li");
    row.dataset.site = origin;
    const stop = document.createElement("button");
    stop.type = "button";
    stop.textContent = "Stop";
    stop.setAttribute("aria-label", `Stop keeping links from ${origin} every time`);
    stop.addEventListener("click", () => unfollow(origin).catch(failed));
    row.append(`${origin} `, stop);
    return row;
  }));
}

function failed(error) {
  const last = node("#page-last");
  last.hidden = false;
  last.dataset.state = "failed";
  last.textContent = String(error?.message ?? error);
}

async function follow({ site, access }) {
  if (!(await extensionApi.permissions.request(access))) {
    failed(`Access to ${site} was not granted. Its pages are kept only when you ask.`);
    return;
  }
  await send({ type: "page.follow", site });
  await refreshPages();
}

async function unfollow(origin) {
  const { unused } = await send({ type: "page.unfollow", site: origin });
  if (unused) await extensionApi.permissions.remove(unused).catch(() => false);
  await refreshPages();
}

async function capture() {
  node("#page-capture").disabled = true;
  try {
    await send({ type: "page.capture" });
  } finally {
    await refreshPages();
  }
}

export async function preparePages(sendMessage) {
  if (send) return refreshPages();
  send = sendMessage;
  const panel = node("#page-panel");
  if (panel) {
    panel.hidden = false;
    const targets = node("#page-targets");
    const held = localStorage.getItem(TARGETS_KEY);
    if ([...targets.options].some((option) => option.value === held)) targets.value = held;
    targets.addEventListener("change", () => localStorage.setItem(TARGETS_KEY, targets.value));
    node("#page-capture").addEventListener("click", () => {
      capture().catch(failed);
    });
    node("#page-follow").addEventListener("click", () => {
      if (offered) follow(offered).catch(failed);
    });
    node("#words-sign").addEventListener("click", signWords);
    node("#words-drop").addEventListener("click", () => {
      if (words) dropWords(words.id).catch(failed);
    });
    document.addEventListener("graphshell-words-kept", (event) => {
      dropWords(event.detail).catch(failed);
    });
    document.addEventListener("graphshell-words-unsigned", (event) => {
      const { id, problem } = JSON.parse(event.detail);
      if (!words || (id && id !== words.id)) return;
      signing = { id: words.id, problem };
      showWords(words);
    });
    extensionApi.storage?.onChanged?.addListener(() => {
      refreshPages().catch((error) => console.error("page status", error));
    });
  }
  return refreshPages();
}

export async function pullPages() {
  const status = await refreshPages();
  if (status.queued === 0) return null;
  const pulled = await send({ type: "page.pull" });
  return pulled.pages.length ? pulled : null;
}

export async function finishPages(keys, counts) {
  if (keys.length === 0) return;
  await send({
    type: "page.ack", keys,
    kept: Number(counts.pageBatchKept || 0),
    unchanged: Number(counts.pageBatchUnchanged || 0),
    refused: Number(counts.pageBatchRefused || 0),
  });
  await refreshPages();
}
