(() => {
  const capture = globalThis.GraphshellPageCapture;
  const MENU_ID = "graphshell.page.capture";
  const QUEUE_KEY = "graphshell.page.queue.v1";
  const STATE_KEY = "graphshell.page.state.v1";
  const SOURCE_KEY = "graphshell.page.source.v1";
  const SIGN_ID = "graphshell.words.sign";
  const WORDS_KEY = "graphshell.page.words.v1";
  const WORDS_CHARS = 100_000;
  const SITES_KEY = "graphshell.page.sites.v1";
  const MOST_SITES = 200;
  const WATCH = { quiet_ms: 2_000, least_ms: 30_000 };
  const REFUSED = {
    private: "Private windows are never kept.",
    address: "This page's address is not a web page or its site is excluded.",
    not_html: "This is not an HTML page.",
    changed: "The page changed while it was being read. Try again.",
    full: "Too many pages are waiting. Open Turnstone Companion so they can be saved.",
    empty: "The page had nothing to keep.",
    no_words: "No words were picked.",
    long_words: "That is too much text for one clip. Pick fewer words.",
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

    async function outcome(tabId, ok, message, refused = ok ? 0 : 1) {
      await mutate(async () => {
        const { state } = await stored();
        await api.storage.local.set({
          [STATE_KEY]: { ...state, refused: state.refused + refused,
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

    async function sites() {
      const held = (await api.storage.local.get([SITES_KEY]))[SITES_KEY];
      return Array.isArray(held) ? held.filter((site) => capture.siteOf(site) === site) : [];
    }

    async function follow(site) {
      if (capture.siteOf(site) !== site || !(await keepAddress()).keep(`${site}/`)) {
        throw new Error(REFUSED.address);
      }
      if (!(await api.permissions.contains(capture.siteAccess(site)))) {
        throw new Error("The browser has not granted access to this site");
      }
      await mutate(async () => {
        const held = (await sites()).filter((other) => other !== site);
        if (held.length >= MOST_SITES) throw new Error("Too many sites are followed. Stop one first.");
        await api.storage.local.set({ [SITES_KEY]: [...held, site].sort() });
      });
      const from = await source();
      if (from) await visited({ ...from, incognito: false });
    }

    async function unfollow(refused) {
      await mutate(async () => {
        const kept = [];
        for (const site of await sites()) if (!(await refused(site))) kept.push(site);
        await api.storage.local.set({ [SITES_KEY]: kept });
      });
    }

    /** Reads a page on a followed site. Answers whether the site is still followed. */
    async function visited(tab) {
      const site = capture.siteOf(tab?.url);
      if (!site || tab.incognito || !(await sites()).includes(site)) return false;
      if (!(await keepAddress()).keep(tab.url)) return false;
      if (!(await api.permissions.contains(capture.siteAccess(site)))) return false;
      const { ok } = await captureTab(tab);
      if (ok) {
        await api.scripting.executeScript({ target: { tabId: tab.id }, func: capture.watchDocument, args: [WATCH] })
          .catch(() => {});
      }
      return true;
    }

    async function accessRemoved() {
      await unfollow(async (site) => !(await api.permissions.contains(capture.siteAccess(site))));
      announce();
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

    /** Holds the words picked on a page until the person signs or discards them. */
    async function pickWords(info, tab) {
      const { keep } = await keepAddress();
      const url = tab.incognito ? null : keep((info.frameId && info.frameUrl) || tab.url);
      if (!url) return outcome(tab.id, false, tab.incognito ? REFUSED.private : REFUSED.address, 0);
      const read = await api.scripting.executeScript({
        target: { tabId: tab.id, frameIds: [info.frameId ?? 0] }, func: () => String(getSelection()),
      }).catch(() => null);
      const text = (String(read?.[0]?.result ?? "").trim() || String(info.selectionText ?? "")).trim();
      if (!text) return outcome(tab.id, false, REFUSED.no_words, 0);
      if (text.length > WORDS_CHARS) return outcome(tab.id, false, REFUSED.long_words, 0);
      await api.storage.session.set({
        [WORDS_KEY]: { id: crypto.randomUUID(), url, title: String(tab.title ?? "").slice(0, 200), text },
      });
      return { ok: true };
    }

    async function pickedWords() {
      if (!api.storage.session) return null;
      return (await api.storage.session.get([WORDS_KEY]))[WORDS_KEY] ?? null;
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
        const site = capture.siteOf(from?.url);
        return { queued: queue.length, state, sites: await sites(), words: await pickedWords(),
          source: from ? { title: from.title, url: from.url, site, access: site && capture.siteAccess(site) } : null };
      }
      if (message.type === "page.follow") {
        await follow(message.site);
        return { sites: await sites() };
      }
      if (message.type === "page.unfollow") {
        await unfollow((site) => site === message.site);
        const held = await sites();
        const access = capture.siteOf(message.site) && capture.siteAccess(message.site);
        const shared = held.some((site) => capture.siteAccess(site).origins[0] === access?.origins[0]);
        return { sites: held, unused: shared ? null : access };
      }
      if (message.type === "page.words.drop") {
        if ((await pickedWords())?.id === message.id) await api.storage.session.remove([WORDS_KEY]);
        return { dropped: true };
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
        if (!api.storage.session) return;
        api.contextMenus?.create({
          id: SIGN_ID, title: "Sign these words as a clip", contexts: ["selection"],
          documentUrlPatterns: ["http://*/*", "https://*/*"],
        }, () => void api.runtime.lastError);
      });
      api.contextMenus?.onClicked.addListener((info, tab) => {
        if (![MENU_ID, SIGN_ID].includes(info.menuItemId) || !tab) return;
        if (!tab.incognito) openPanel(tab);
        if (info.menuItemId === SIGN_ID) {
          pickWords(info, tab).catch((error) => console.error("Graphshell picked words", error));
          return;
        }
        rememberSource(tab).catch((error) => console.error("Graphshell page source", error));
        captureTab(tab).catch((error) => console.error("Graphshell page links", error));
      });
    }

    return { install, handle, captureTab, visited, accessRemoved, rememberSource, policyChanged };
  }

  globalThis.GraphshellPageWorker = Object.freeze({ createPageWorker, MENU_ID, QUEUE_KEY });
})();
