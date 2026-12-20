const $ = (id) => document.getElementById(id);

const hash = new URLSearchParams(location.hash.slice(1));
if (hash.get("signal")) $("signal").value = hash.get("signal");
if (hash.get("invite")) $("fragment").value = hash.get("invite");

let allowed = null;

$("invite-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const signal = $("signal").value.trim().replace(/\/+$/, "");
  $("status").textContent = "fetching the allowed query";
  try {
    const response = await fetch(`${signal}/query`);
    if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
    allowed = await response.text();
    $("query-text").textContent = allowed;
    $("query-box").hidden = false;
    $("status").textContent = "ready to run";
  } catch (error) {
    $("status").textContent = `Failed · GET /query: ${error.message}`;
  }
});

$("run").addEventListener("click", async () => {
  if (allowed === null) return;
  $("run").disabled = true;
  const module = await import("./pkg/graphshell_web.js");
  await module.default();
  const fragment = $("fragment").value.trim();
  try {
    module.query_remote($("signal").value.trim(), fragment || undefined, allowed);
  } catch (error) {
    $("status").textContent = `Failed · ${error}`;
    $("run").disabled = false;
  }
});
