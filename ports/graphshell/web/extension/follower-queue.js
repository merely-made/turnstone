(function () {
  const ACK_MS = 4000;
  const REPLY_MS = 15000;
  const ADMIT_STALE_MS = 10000;

  const unanswered = (id) => ({
    id,
    view: "",
    status: "refused",
    reason: "No answer from the view that edits. The edit may still be saved; check the graph before trying again",
  });

  function createSender({ post, schedule, cancel, deliver }) {
    const open = new Map();
    let remounting = false;

    function send(entry) {
      post({ type: "edit", request: entry.request });
    }
    function wait(entry, ms) {
      if (entry.timer) cancel(entry.timer);
      entry.timer = schedule(() => expire(entry.request.id), ms);
    }
    function finish(id, reply) {
      const entry = open.get(id);
      if (!entry) return;
      if (entry.timer) cancel(entry.timer);
      open.delete(id);
      deliver(reply, entry.request);
    }
    function expire(id) {
      const entry = open.get(id);
      if (!entry) return;
      entry.timer = null;
      if (!remounting && !entry.timeoutResent) {
        entry.timeoutResent = true;
        send(entry);
        wait(entry, REPLY_MS);
      } else {
        finish(id, unanswered(id));
      }
    }

    return {
      submit(request) {
        if (open.has(request.id)) return;
        const entry = { request, timeoutResent: false, timer: null };
        open.set(request.id, entry);
        if (!remounting) send(entry);
        wait(entry, remounting ? REPLY_MS : ACK_MS);
      },
      onMessage(data) {
        if (data?.type === "edit-received") {
          const entry = open.get(data.id);
          if (entry) wait(entry, REPLY_MS);
        } else if (data?.type === "edit-reply" && data.reply) {
          finish(data.reply.id, data.reply);
        } else if (data?.type === "writer-ready") {
          remounting = false;
          for (const entry of open.values()) {
            send(entry);
            wait(entry, REPLY_MS);
          }
        }
      },
      beginRemount() {
        remounting = true;
        for (const entry of open.values()) wait(entry, REPLY_MS);
      },
      pending: () => open.size,
    };
  }

  function createReceiver({ post, admit, now }) {
    const inflight = new Map();
    return {
      onMessage(data) {
        if (data?.type !== "edit") return;
        const request = data.request;
        if (!request || typeof request.id !== "string" || !request.id) return;
        post({ type: "edit-received", id: request.id });
        const since = inflight.get(request.id);
        if (since !== undefined && now() - since < ADMIT_STALE_MS) return;
        inflight.set(request.id, now());
        admit(JSON.stringify(request));
      },
      answered(json) {
        let reply;
        try {
          reply = JSON.parse(json);
        } catch {
          return;
        }
        inflight.delete(reply.id);
        post({ type: "edit-reply", reply });
      },
      busy: () => inflight.size > 0,
      announce: () => post({ type: "writer-ready" }),
    };
  }

  globalThis.GraphshellFollowerQueue = { createSender, createReceiver };
})();
