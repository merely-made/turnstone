import { handOffFriends, reachDevice } from "./extension-device.js";
import { forgetPermissionsNotIn, keepPermission, readingRequest } from "./extension-friend.js";

const node = (id) => document.querySelector(id);
const SERVICES_KEY = "graphshell.smolweb.services.v1";
const DEVICE_WAIT_MS = 10_000;
const DEVICE = `[[gateways]]
name = "This computer"
operator = "you"
endpoint = "device:"
`;
const listsDevice = (list) => /^\s*endpoint\s*=\s*"device:"\s*$/m.test(list);

/** Puts this computer first. */
export function withDevice(list) {
  return withFirst(list, DEVICE);
}

/** Puts a friend's computer after this one and before everything else. */
export function withFriend(list, { id, from }) {
  const friend = `[[gateways]]\nname = ${JSON.stringify(from)}\noperator = "a friend"\nendpoint = "friend:${id}"\n`;
  if (list.includes(`friend:${id}`)) return list;
  if (!listsDevice(list)) return withFirst(list, friend);
  return list.replace(/^(\s*endpoint\s*=\s*"device:"\s*)$/m, (line) => `${line.trimEnd()}\n\n${friend}`);
}

/** Keys with no table of their own must stay above every table. */
function withFirst(list, gateway) {
  const lines = list.replace(/^\s*gateways\s*=\s*\[\s*\]\s*$/m, "").trim().split("\n");
  const table = lines.findIndex((line) => /^\s*\[/.test(line));
  const at = table < 0 ? lines.length : table;
  return [...lines.slice(0, at), gateway, ...lines.slice(at)].join("\n").trim() + "\n";
}

/** Says which Djinn this extension uses, where it is, and whether pages are read through it. */
export async function describeDjinn(listed, reach = reachDevice) {
  let name;
  try {
    name = await reach(AbortSignal.timeout(DEVICE_WAIT_MS));
  } catch (error) {
    return { running: false, text: `Not reached · ${error.message}.` };
  }
  return {
    running: true,
    text: `Djinn on this computer${name ? ` (${name})` : ""}: running. ${listed
      ? "It is in the list below, so it reads pages for you in that order."
      : "It is not in the list below, so it reads no pages for you."}`,
  };
}

async function bundled() {
  return (await fetch("smolweb-services.toml")).text();
}

export async function prepareSmolweb() {
  const panel = node("#smolweb-panel");
  if (!panel) return;
  panel.hidden = false;
  void handOffFriends();
  const text = node("#smolweb-services");
  const status = node("#smolweb-status");
  const device = node("#smolweb-device");
  const djinn = node("#smolweb-djinn");
  let asked = 0;
  const lookForDjinn = async () => {
    if (!panel.open) return;
    const ask = ++asked;
    djinn.textContent = "Looking for Djinn on this computer…";
    const { running, text: found } = await describeDjinn(listsDevice(localStorage.getItem(SERVICES_KEY) ?? ""));
    if (ask !== asked) return;
    djinn.dataset.state = running ? "ready" : "failed";
    djinn.textContent = found;
    if (running) void handOffFriends();
  };
  panel.addEventListener("toggle", lookForDjinn);
  const show = async () => {
    const own = localStorage.getItem(SERVICES_KEY);
    text.value = own ?? await bundled();
    device.disabled = listsDevice(text.value);
    status.textContent = own === null ? "Using the list that came with this extension."
      : "Using your own list.";
  };
  const save = async (list, saved) => {
    const { check_smolweb_services: check } = await import("./pkg/graphshell_web.js");
    const problem = check(list);
    status.dataset.state = problem ? "failed" : "ready";
    if (problem) {
      status.textContent = `Not saved · ${problem}`;
      return;
    }
    localStorage.setItem(SERVICES_KEY, list);
    forgetPermissionsNotIn(list);
    text.value = list;
    device.disabled = listsDevice(list);
    status.textContent = saved;
    lookForDjinn();
  };
  node("#smolweb-save").addEventListener("click", () => save(text.value, "Saved. The next read uses this list."));
  device.addEventListener("click", async () => {
    device.disabled = true;
    status.dataset.state = "ready";
    status.textContent = "Asking this computer…";
    try {
      await reachDevice(AbortSignal.timeout(DEVICE_WAIT_MS));
    } catch (error) {
      device.disabled = false;
      status.dataset.state = "failed";
      status.textContent = `Not added · ${error.message}`;
      return;
    }
    await save(withDevice(text.value), "This computer now reads Gemini and Gopher pages first. Remove it from the list to stop.");
  });
  const refused = (error) => {
    status.dataset.state = "failed";
    status.textContent = `Not done · ${error.message}`;
  };
  node("#friend-request").addEventListener("click", async () => {
    try {
      const file = await readingRequest(node("#friend-name").value);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(new Blob([file], { type: "application/json" }));
      link.download = "gemini-reading-request.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
      status.dataset.state = "ready";
      status.textContent = "Saved. Give the file to your friend, then open the file they send back.";
    } catch (error) {
      refused(error);
    }
  });
  node("#friend-permission").addEventListener("change", async ({ target }) => {
    const [file] = target.files;
    if (!file) return;
    try {
      const friend = await keepPermission(await file.text());
      void handOffFriends();
      const until = new Date(friend.ends).toLocaleDateString();
      await save(withFriend(text.value, friend), `${friend.from} now reads Gemini pages for you, until ${until}.`);
    } catch (error) {
      refused(error);
    }
    target.value = "";
  });
  node("#smolweb-reset").addEventListener("click", () => {
    localStorage.removeItem(SERVICES_KEY);
    forgetPermissionsNotIn("");
    status.dataset.state = "ready";
    show();
    lookForDjinn();
  });
  await show();
  await lookForDjinn();
}
