const node = (id) => document.querySelector(id);
const SERVICES_KEY = "graphshell.smolweb.services.v1";

async function bundled() {
  return (await fetch("smolweb-services.toml")).text();
}

export async function prepareSmolweb() {
  const panel = node("#smolweb-panel");
  if (!panel) return;
  panel.hidden = false;
  const text = node("#smolweb-services");
  const status = node("#smolweb-status");
  const show = async () => {
    const own = localStorage.getItem(SERVICES_KEY);
    text.value = own ?? await bundled();
    status.textContent = own === null ? "Using the list that came with this extension."
      : "Using your own list.";
  };
  node("#smolweb-save").addEventListener("click", async () => {
    const { check_smolweb_services: check } = await import("./pkg/graphshell_web.js");
    const problem = check(text.value);
    status.dataset.state = problem ? "failed" : "ready";
    if (problem) {
      status.textContent = `Not saved · ${problem}`;
      return;
    }
    localStorage.setItem(SERVICES_KEY, text.value);
    status.textContent = "Saved. The next read uses this list.";
  });
  node("#smolweb-reset").addEventListener("click", () => {
    localStorage.removeItem(SERVICES_KEY);
    status.dataset.state = "ready";
    show();
  });
  await show();
}
