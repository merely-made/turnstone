import { reviewNote } from "./joint-window.js";
import { personalFiles } from "./personal-files.js";
import { defineElements } from "./mount.js";
import { withWriter, profileKey } from "./pane-channel.js";
import { attachWindows } from "./pane-owner.js";

const currentProfile = () => localStorage.getItem(profileKey);

function openProfile() {
  let profile = currentProfile();
  if (profile === null) {
    profile = JSON.stringify({
      schema: "graphshell.local-profile/v1",
      id: crypto.randomUUID(),
      browser: "web",
    });
    localStorage.setItem(profileKey, profile);
  }
  return profile;
}

function mount(root, startup, module, host, stop) {
  const observer = new MutationObserver(() => {
    const error = root.dataset.mountError ?? root.dataset.error;
    if (error) {
      root.hidden = true;
      startup.textContent = "Turnstone could not open: " + error;
      startup.hidden = false;
      stop();
    } else if (root.dataset.ready === "true") {
      startup.hidden = true;
    } else return;
    observer.disconnect();
  });
  observer.observe(root, { attributes: true, attributeFilter: ["data-ready", "data-mount-error", "data-error"] });
  defineElements({ ...module, mount: element => host.mount(element) });
}

export async function startTurnstone(root, startup, selection, takeover = null) {
  const params = new URLSearchParams(location.search);
  if ([...params.keys()].some(key => key !== "render_backend") || params.size > 1) {
    throw new Error("Only the render_backend option is available on the local application.");
  }
  const backend = params.get("render_backend") ?? "auto";
  if (!["auto", "webgpu", "webgl2"].includes(backend)) {
    throw new Error(`invalid render_backend: ${backend}`);
  }
  const module = await import("./pkg/graphshell_web.js");
  await module.default();
  const host = new module.TurnstoneHost(selection.source, selection.entry);
  root.dataset.application = host.id;
  root.dataset.applicationRevision = String(host.revision);
  root.dataset.applicationEntry = host.entry;
  root.dataset.unavailableTools = host.unavailable_tools;
  const closed = Promise.withResolvers();
  let hidden = false;
  function stop() {
    hidden = true;
    closed.resolve();
  }
  window.addEventListener("pagehide", stop, { once: true });
  try {
    await withWriter(navigator.locks, currentProfile, host, takeover, async () => {
      if (hidden) return;
      takeover?.resume();
      const profile = takeover?.profile ?? openProfile();
      window.graphshellLocalProfileJson = profile;
      window.addEventListener("pageshow", event => {
        if (event.persisted) location.reload();
      });
      const release = attachWindows(root, module, { ...selection, entry: host.entry, profile,
        application: host.id, revision: String(host.revision) });
      try {
        root.turnstoneJoint = reviewNote;
        root.turnstoneFiles = personalFiles();
        mount(root, startup, module, host, stop);
        await closed.promise;
      } finally {
        delete root.turnstoneJoint;
        delete root.turnstoneFiles;
        release();
        root.graphshellModule?.dispose_tree?.(root);
      }
    });
  } finally {
    window.removeEventListener("pagehide", stop);
  }
}
