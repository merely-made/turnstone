import { startTurnstone } from "./workspace-window.js";

const root = document.querySelector("[data-turnstone]");
const startup = document.getElementById("startup");
const source = document.getElementById("turnstone-application")?.textContent;

try {
  await startTurnstone(root, startup, { source, entry: root.dataset.entry });
} catch (error) {
  root.hidden = true;
  startup.textContent = "Turnstone could not open: " + (error?.message ?? error);
  startup.hidden = false;
}
