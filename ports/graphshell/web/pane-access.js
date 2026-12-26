const region = '[data-cambium-mirror] [data-node][aria-label="Detached pane"]';
// All that the mirror writes but the ids of other elements, which name nothing in the pane's page.
const attributes = ["role", "lang", "tabindex", ...["label", "description", "roledescription",
  "keyshortcuts", "level", "posinset", "setsize", "modal", "busy", "disabled", "selected",
  "expanded", "current", "pressed", "checked", "multiselectable", "multiline", "placeholder",
  "autocomplete", "readonly", "required", "invalid", "live", "atomic", "orientation", "haspopup",
  "valuenow", "valuemin", "valuemax", "valuetext", "rowcount", "colcount", "rowindex", "colindex",
  "rowspan", "colspan", "sort"].map(name => `aria-${name}`)];

function project(element) {
  const attrs = Object.fromEntries(attributes
    .filter(name => element.hasAttribute(name)).map(name => [name, element.getAttribute(name)]));
  let text = element.firstChild?.nodeType === 3 ? element.firstChild.textContent : "";
  const kind = element.localName;
  if (kind === "input" || kind === "textarea") {
    // A text field of the page's own. Its default value is what the app says it holds.
    text = element.defaultValue;
    attrs.role ??= "textbox";
    if (kind === "textarea") attrs["aria-multiline"] = "true";
  }
  return { id: element.dataset.node, attrs, text, children: Array.from(element.children, project) };
}

export function paneAccess(root) {
  let current;
  let last;
  let version = 0;
  const observer = new MutationObserver(() => { last = undefined; });
  return {
    update(send) {
      if (!current?.isConnected) {
        current = root.querySelector(region);
        observer.disconnect();
        if (!current) return;
        observer.observe(current, { attributes: true, attributeFilter: [...attributes, "value"], childList: true,
          characterData: true, subtree: true });
        last = undefined;
      }
      if (!last) {
        last = project(current);
        send("access", { version: ++version, nodes: last.children });
      }
    },
    act(input) {
      if (!current?.isConnected || version !== input.version || !last || observer.takeRecords().length) {
        last = undefined;
        return false;
      }
      const element = current.querySelector('[data-node="' + input.node + '"]');
      if (!element || element.getAttribute("aria-disabled") === "true") return false;
      if (input.action === "focus") {
        element.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
      } else {
        element.click();
      }
      return true;
    },
    stop() { observer.disconnect(); },
  };
}

export function paneControls(root, send) {
  const elements = new Map();
  let version = 0;
  function activate(event) {
    const node = event.target.dataset.node;
    if (event.isTrusted && elements.has(node)) {
      send({ type: "access", node, version, action: event.type === "click" ? "click" : "focus" });
    }
  }
  for (const type of ["click", "focusin"]) root.addEventListener(type, activate);
  return ({ nodes, version: next }) => {
    if (next <= version) return;
    version = next;
    const live = new Set();
    function sync(parent, items) {
      let index = 0;
      for (const { id, attrs, text, children } of items) {
        live.add(id);
        let element = elements.get(id);
        if (!element) {
          element = document.createElement("div");
          element.dataset.node = id;
          element.append(document.createTextNode(""));
          elements.set(id, element);
        }
        for (const name of attributes) {
          if (Object.hasOwn(attrs, name)) element.setAttribute(name, name === "tabindex" ? "0" : attrs[name]);
          else element.removeAttribute(name);
        }
        if (element.firstChild.data !== text) element.firstChild.data = text;
        if (parent.children[index] !== element) parent.insertBefore(element, parent.children[index] ?? null);
        index++;
        sync(element, children);
      }
    }
    sync(root, nodes);
    for (const [id, element] of elements) {
      if (!live.has(id)) {
        elements.delete(id);
        element.remove();
      }
    }
  };
}
