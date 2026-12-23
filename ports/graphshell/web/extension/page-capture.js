(() => {
  const QUEUE_PAGES = 8;
  const QUEUE_BYTES = 4 * 1024 * 1024;
  const PULL_PAGES = 4;
  const PULL_BYTES = 1024 * 1024;
  const HTML_BYTES = 384 * 1024;
  const LIMITS = Object.freeze({
    html_chars: HTML_BYTES, href_chars: 4096, nodes: 60_000, depth: 160, title_chars: 1024,
  });
  const COVERAGE = ["frames", "shadow_roots", "closed_components", "hidden", "fields", "withheld_links",
    "other_links", "data_blocks"];

  function snapshotDocument(settings) {
    const doc = document;
    if (!/^(text\/html|application\/xhtml\+xml)$/.test(doc.contentType)) return { refused: "not_html" };
    const { limits, excluded_origins: excluded, strip_query: stripQuery } = settings;
    const coverage = { truncated: false, frames: 0, shadow_roots: 0, closed_components: 0, hidden: 0,
      fields: 0, withheld_links: 0, other_links: 0, data_blocks: 0 };
    const skip = new Set(["script", "style", "noscript", "template", "svg", "math", "canvas", "object",
      "embed", "audio", "video", "map", "link", "meta", "base", "noembed", "noframes", "title"]);
    const fields = new Set(["input", "textarea", "select", "option", "optgroup", "datalist", "output"]);
    const frames = new Set(["iframe", "frame"]);
    const empty = new Set(["br", "hr", "wbr", "img", "area", "col", "source", "track", "param"]);
    const raw = new Set(["xmp", "plaintext", "listing"]);
    const escapeText = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    const escapeValue = (text) => escapeText(text).replace(/"/g, "&quot;");
    const parts = [];
    let length = 0;
    let nodes = 0;
    const room = (text) => length + text.length <= limits.html_chars;
    const push = (text) => { parts.push(text); length += text.length; };

    const href = (element) => {
      const written = element.getAttribute("href");
      if (written === null) return null;
      let target;
      try {
        target = new URL(written, doc.baseURI);
      } catch {
        coverage.other_links += 1;
        return null;
      }
      if (target.protocol !== "http:" && target.protocol !== "https:") {
        coverage.other_links += 1;
        return null;
      }
      if (excluded.includes(target.origin) || target.username || target.password
          || written.length > limits.href_chars) {
        coverage.withheld_links += 1;
        return null;
      }
      return stripQuery ? written.replace(/\?[^#]*/, "") : written;
    };
    const shown = (element) => {
      if (element.hidden || element.getAttribute("aria-hidden") === "true") return false;
      if (typeof element.checkVisibility !== "function" || element.checkVisibility()) return true;
      return getComputedStyle(element).display === "contents";
    };
    const painted = (element) => typeof element.checkVisibility !== "function"
      || getComputedStyle(element).visibility === "visible";

    const stack = [];
    const enter = (element, depth) => {
      const name = element.localName;
      if (name === "script" && element.type.trim().toLowerCase() === "application/ld+json") {
        const text = element.textContent;
        const block = `<script type="application/ld+json">${text}</scr` + "ipt>";
        if (/<\/script|<!--/i.test(text) || !room(block)) {
          coverage.truncated = true;
        } else {
          coverage.data_blocks += 1;
          push(block);
        }
        return;
      }
      if (frames.has(name)) { coverage.frames += 1; return; }
      if (fields.has(name) || element.isContentEditable) { coverage.fields += 1; return; }
      if (skip.has(name)) return;
      if (!shown(element)) { coverage.hidden += 1; return; }
      if (element.shadowRoot) coverage.shadow_roots += 1;
      else if (name.includes("-")) coverage.closed_components += 1;
      if (depth > limits.depth) { coverage.truncated = true; return; }
      const tag = raw.has(name) ? "pre" : /^[a-z][a-z0-9]*$/.test(name) ? name : "span";
      let open = `<${tag}`;
      for (const attribute of ["id", "lang", "dir", "alt"]) {
        const value = element.getAttribute(attribute);
        if (value !== null && value.length <= 512) open += ` ${attribute}="${escapeValue(value)}"`;
      }
      if (name === "a") {
        const target = href(element);
        if (target !== null) open += ` href="${escapeValue(target)}"`;
        const rel = element.getAttribute("rel");
        if (rel !== null && rel.length <= 512) open += ` rel="${escapeValue(rel)}"`;
      }
      open += ">";
      const close = empty.has(tag) ? "" : `</${tag}>`;
      if (!room(open + close)) { coverage.truncated = true; return; }
      push(open);
      if (!close) return;
      length += close.length;
      stack.push({ close });
      const paint = painted(element);
      for (let child = element.lastChild; child; child = child.previousSibling) {
        stack.push({ node: child, depth: depth + 1, paint });
      }
    };

    for (const block of doc.head?.querySelectorAll("script") ?? []) {
      if (block.type.trim().toLowerCase() === "application/ld+json") enter(block, 0);
    }
    if (doc.body) enter(doc.body, 0);
    while (stack.length) {
      const next = stack.pop();
      if (next.close !== undefined) { parts.push(next.close); continue; }
      nodes += 1;
      if (nodes > limits.nodes) { coverage.truncated = true; continue; }
      if (next.node.nodeType === Node.TEXT_NODE) {
        if (!next.paint) continue;
        const text = escapeText(next.node.nodeValue);
        if (room(text)) push(text); else coverage.truncated = true;
      } else if (next.node.nodeType === Node.ELEMENT_NODE) {
        enter(next.node, next.depth);
      }
    }
    return {
      url: location.href, base: doc.baseURI, title: (doc.title || "").slice(0, limits.title_chars),
      html: parts.join(""), coverage,
    };
  }

  const byteLength = (text) => new TextEncoder().encode(text).length;
  const count = (value) => (Number.isInteger(value) && value > 0 ? Math.min(value, 1_000_000) : 0);

  /** Runs in a page the person asked to follow. It says only that the page changed. */
  function watchDocument({ quiet_ms, least_ms }) {
    if (globalThis.graphshellWatching) return;
    globalThis.graphshellWatching = true;
    const { runtime } = globalThis.browser ?? globalThis.chrome;
    let timer = null;
    let last = Date.now();
    const observer = new MutationObserver(() => {
      timer ??= setTimeout(async () => {
        last = Date.now();
        const answer = await Promise.resolve(runtime.sendMessage({ type: "page.changed" })).catch(() => null);
        timer = null;
        if (answer?.watching === true) return;
        observer.disconnect();
        globalThis.graphshellWatching = false;
      }, Math.max(quiet_ms, last + least_ms - Date.now()));
    });
    observer.observe(document, { subtree: true, childList: true, characterData: true,
      attributes: true, attributeFilter: ["href"] });
  }

  function siteOf(address) {
    try {
      const url = new URL(address);
      return ["http:", "https:"].includes(url.protocol) ? url.origin : null;
    } catch {
      return null;
    }
  }

  /** The browser permission that covers a site. Firefox refuses a pattern that names a port. */
  function siteAccess(site) {
    const url = new URL(site);
    return { origins: [`${url.protocol}//${url.hostname}/*`] };
  }

  function documentKey(address) {
    try {
      const url = new URL(String(address));
      url.hash = "";
      return url.href;
    } catch {
      return null;
    }
  }

  function sanitizePage(value, keepAddress) {
    if (!value || value.private === true || typeof value.html !== "string") return null;
    const url = keepAddress(value.url);
    if (!url || !value.html || byteLength(value.html) > 3 * HTML_BYTES) return null;
    let base;
    try {
      base = new URL(String(value.base));
      if (!/^https?:$/.test(base.protocol)) base = new URL(url);
      base.username = "";
      base.password = "";
      base.hash = "";
      if (!keepAddress(base.href)) return null;
    } catch {
      base = new URL(url);
    }
    const coverage = { truncated: value.coverage?.truncated === true };
    for (const name of COVERAGE) coverage[name] = count(value.coverage?.[name]);
    return {
      url, base: keepAddress(base.href), title: String(value.title ?? "").slice(0, LIMITS.title_chars),
      html: value.html, coverage, private: false,
      at_ms: Number.isFinite(value.at_ms) ? Math.max(0, Math.trunc(value.at_ms)) : 0,
    };
  }

  const pageKey = (page) => `${page.url}\u0000${page.at_ms}`;

  function admitPage(queue, page) {
    const next = [...queue.filter((held) => held.url !== page.url), page];
    const bytes = next.reduce((sum, held) => sum + byteLength(held.html), 0);
    return next.length > QUEUE_PAGES || bytes > QUEUE_BYTES ? null : next;
  }

  function takeDelivery(queue) {
    const pages = [];
    let bytes = 0;
    for (const page of queue) {
      const size = byteLength(page.html);
      if (pages.length > 0 && (pages.length >= PULL_PAGES || bytes + size > PULL_BYTES)) break;
      pages.push(page);
      bytes += size;
    }
    return pages;
  }

  function stricter(before, after) {
    return (after.strip_query && !before.strip_query)
      || after.excluded_origins.some((origin) => !before.excluded_origins.includes(origin))
      || before.accepted_schemes.some((scheme) => !after.accepted_schemes.includes(scheme));
  }

  globalThis.GraphshellPageCapture = Object.freeze({
    LIMITS, QUEUE_PAGES, snapshotDocument, watchDocument, siteOf, siteAccess, documentKey, sanitizePage, pageKey, admitPage, takeDelivery, stricter,
  });
})();
