import { defineElements } from "./mount.js";

const root = document.querySelector("[data-turnstone]");
const startup = document.getElementById("startup");

function showFailure(error) {
  root.hidden = true;
  startup.textContent = "Turnstone could not open: " + (error.message ?? error);
  startup.hidden = false;
}

async function openProfile() {
  const key = "turnstone.profile.v1";
  let profile = localStorage.getItem(key);
  if (profile === null) {
    profile = JSON.stringify({
      schema: "graphshell.local-profile/v1",
      id: crypto.randomUUID(),
      browser: "web",
    });
    localStorage.setItem(key, profile);
  }
  window.graphshellLocalProfileJson = profile;
  const module = await import("./pkg/graphshell_web.js");
  await module.default();
  const observer = new MutationObserver(() => {
    const error = root.dataset.mountError ?? root.dataset.error;
    if (error) showFailure(error);
    else if (root.dataset.ready === "true") startup.hidden = true;
    else return;
    observer.disconnect();
  });
  observer.observe(root, { attributes: true, attributeFilter: ["data-ready", "data-mount-error", "data-error"] });
  defineElements({ ...module, mount: module.mount_tree });
}

try {
  const params = new URLSearchParams(location.search);
  if ([...params.keys()].some(key => key !== "render_backend") || params.size > 1) {
    throw new Error("Only the render_backend option is available on the local application.");
  }
  if (!navigator.locks) throw new Error("This browser cannot lock the local profile for writing.");
  window.addEventListener("pageshow", event => {
    if (event.persisted) location.reload();
  });
  await navigator.locks.request("turnstone.local.writer.v1", { ifAvailable: true }, async lock => {
    if (!lock) throw new Error("Your Mere is already open in another tab.");
    const closed = new Promise(resolve => window.addEventListener("pagehide", resolve, { once: true }));
    await openProfile();
    await closed;
    root.graphshellModule?.dispose_tree?.(root);
  });
} catch (error) {
  showFailure(error);
}
