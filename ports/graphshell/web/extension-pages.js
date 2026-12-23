const node = (id) => document.querySelector(id);
const TARGETS_KEY = "graphshell.page.targets.v1";
const extensionApi = globalThis.browser ?? globalThis.chrome;
let send = null;
let offered = null;

export const pageTargets = () => Number(globalThis.localStorage?.getItem(TARGETS_KEY) || node("#page-targets")?.value || 64);

function plural(count, one, many) {
  return `${count} ${count === 1 ? one : many}`;
}

export async function refreshPages() {
  const status = await send({ type: "page.status" });
  const line = node("#page-status");
  if (!line) return status;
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
