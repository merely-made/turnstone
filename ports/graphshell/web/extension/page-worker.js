(() => {
  const capture = globalThis.GraphshellPageCapture;
  const MENU_ID = "graphshell.page.capture";
  const QUEUE_KEY = "graphshell.page.queue.v1";
  const STATE_KEY = "graphshell.page.state.v1";
  const SOURCE_KEY = "graphshell.page.source.v1";
  const REFUSED = {
    private: "Private windows are never kept.",
    address: "This page's address is not a web page or its site is excluded.",
    not_html: "This is not an HTML page.",
    changed: "The page changed while it was being read. Try again.",
    full: "Too many pages are waiting. Open Turnstone Companion so they can be saved.",
    empty: "The page had nothing to keep.",
  };

  function createPageWorker({ api, policy, mutate, announce, now }) {
    const keepAddress = async () => {
      const current = await policy();
      return { current, keep: (address) => globalThis.GraphshellCaptureModel.keepAddress(address, current) };
    };

    async function stored() {
      const held = await api.storage.local.get([QUEUE_KEY, STATE_KEY]);
      return {
        queue: Array.isArray(held[QUEUE_KEY]) ? held[QUEUE_KEY] : [],
        state: { kept: 0, unchanged: 0, refused: 0, discarded: 0, last: null, ...(held[STATE_KEY] ?? {}) },
      };
    }

    async function badge(tabId, text, title) {
      try {
        await api.action.setBadgeText({ tabId, text });
        await api.action.setTitle({ tabId, title });
      } catch {
      }
    }

    async function outcome(tabId, ok, message) {
      await mutate(async () => {
        const { state } = await stored();
        await api.storage.local.set({
          [STATE_KEY]: { ...state, refused: state.refused + (ok ? 0 : 1),
            last: { ok, message, at_ms: now() } },
        });
      });
      await badge(tabId, ok ? "✓" : "!", message);
      announce();
      return { ok, message };
    }

    async function captureTab(tab) {
      if (tab?.id === undefined) return outcome(undefined, false, REFUSED.address);
      if (tab.incognito) return outcome(tab.id, false, REFUSED.private);
      const { current, keep } = await keepAddress();
      if (tab.url && !keep(tab.url)) return outcome(tab.id, false, REFUSED.address);
      let injected;
      try {
        injected = await api.scripting.executeScript({
          target: { tabId: tab.id }, func: capture.snapshotDocument,
          args: [{ limits: { ...capture.LIMITS }, excluded_origins: current.excluded_origins,
            strip_query: current.strip_query }],
        });
      } catch (error) {
        return outcome(tab.id, false, `The browser refused to read this page: ${error?.message ?? error}`);
      }
      const read = injected?.[0]?.result;
      if (!read || read.refused) return outcome(tab.id, false, REFUSED[read?.refused] ?? REFUSED.not_html);
      if (tab.url && capture.documentKey(tab.url) !== capture.documentKey(read.url)) {
        return outcome(tab.id, false, REFUSED.changed);
      }
      const refusal = await mutate(async () => {
        const latest = await keepAddress();
        const page = capture.stricter(current, latest.current) ? null
          : capture.sanitizePage({ ...read, at_ms: now(), private: false }, latest.keep);
        if (!page) return read.html ? REFUSED.address : REFUSED.empty;
        const { queue } = await stored();
        const next = capture.admitPage(queue, page);
        if (!next) return REFUSED.full;
        await api.storage.local.set({ [QUEUE_KEY]: next });
        return null;
      });
      return refusal ? outcome(tab.id, false, refusal)
        : outcome(tab.id, true, "This page's links are waiting to be saved in Turnstone Companion.");
    }

    async function rememberSource(tab) {
      if (!api.storage.session) return;
      const { keep } = await keepAddress();
      const usable = tab?.id !== undefined && !tab.incognito && tab.url && keep(tab.url);
      await api.storage.session.set({
        [SOURCE_KEY]: usable ? { id: tab.id, url: tab.url, title: String(tab.title ?? "").slice(0, 200) } : null,
      });
    }

    async function source() {
      if (!api.storage.session) return null;
      return (await api.storage.session.get([SOURCE_KEY]))[SOURCE_KEY] ?? null;
    }

    async function policyChanged(before, after) {
      if (!capture.stricter(before, after)) return;
      const { queue, state } = await stored();
      if (queue.length === 0) return;
      await api.storage.local.set({
        [QUEUE_KEY]: [],
        [STATE_KEY]: { ...state, discarded: state.discarded + queue.length },
      });
    }

    async function handle(message) {
      if (message.type === "page.status") {
        const { queue, state } = await stored();
        const from = await source();
        return { queued: queue.length, state, source: from ? { title: from.title, url: from.url } : null };
      }
      if (message.type === "page.capture") {
        const from = await source();
        if (!from) throw new Error("Click the Turnstone Companion button on a web page first");
        return captureTab({ id: from.id, url: from.url, incognito: false });
      }
      if (message.type === "page.pull") {
        const { keep } = await keepAddress();
        const pages = capture.takeDelivery((await stored()).queue).filter((page) => keep(page.url));
        return { pages, keys: pages.map(capture.pageKey) };
      }
      if (message.type === "page.ack") {
        const keys = Array.isArray(message.keys) ? message.keys : [];
        if (keys.length > capture.QUEUE_PAGES || keys.some((key) => typeof key !== "string")) {
          throw new Error("Invalid page acknowledgement");
        }
        await mutate(async () => {
          const { queue, state } = await stored();
          const done = new Set(keys);
          const bounded = (value) => (Number.isInteger(value) && value > 0 ? Math.min(value, 1000) : 0);
          await api.storage.local.set({
            [QUEUE_KEY]: queue.filter((page) => !done.has(capture.pageKey(page))),
            [STATE_KEY]: { ...state, kept: state.kept + bounded(message.kept),
              unchanged: state.unchanged + bounded(message.unchanged),
              refused: state.refused + bounded(message.refused),
              last: { ok: !message.refused, at_ms: now(),
                message: message.refused ? "A page was refused by the app." : "Saved in your graph." } },
          });
        });
        return { acknowledged: keys.length };
      }
      throw new Error(`Unknown Graphshell extension message: ${message.type}`);
    }

    function openPanel(tab) {
      try {
        const opened = api.sidePanel?.open ? api.sidePanel.open({ windowId: tab.windowId })
          : api.sidebarAction?.open?.();
        Promise.resolve(opened).catch(() => {});
      } catch {
      }
    }

    function install() {
      api.runtime.onInstalled?.addListener(() => {
        api.contextMenus?.create({
          id: MENU_ID, title: "Keep this page's links", contexts: ["page", "action"],
          documentUrlPatterns: ["http://*/*", "https://*/*"],
        }, () => void api.runtime.lastError);
      });
      api.contextMenus?.onClicked.addListener((info, tab) => {
        if (info.menuItemId !== MENU_ID || !tab) return;
        if (!tab.incognito) openPanel(tab);
        captureTab(tab).catch((error) => console.error("Graphshell page links", error));
      });
    }

    return { install, handle, captureTab, rememberSource, policyChanged };
  }

  globalThis.GraphshellPageWorker = Object.freeze({ createPageWorker, MENU_ID, QUEUE_KEY });
})();
