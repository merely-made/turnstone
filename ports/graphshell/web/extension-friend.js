const KEPT = "graphshell.friend.v1";
const KEY_BYTES = 32;

const hex = (bytes) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
const unhex = (text) => Uint8Array.from(text.match(/../g) ?? [], (pair) => parseInt(pair, 16));

function kept(storage) {
  return JSON.parse(storage.getItem(KEPT) ?? '{"permissions":{}}');
}

/** This browser's own key for reading through friends. Made the first time it is needed. */
function secret(storage) {
  const all = kept(storage);
  if (!all.secret) {
    all.secret = hex(crypto.getRandomValues(new Uint8Array(KEY_BYTES)));
    storage.setItem(KEPT, JSON.stringify(all));
  }
  return unhex(all.secret);
}

let loading = null;
function reader() {
  loading ??= import("./pkg/friend/graphshell_friend.js").then(async (module) => {
    await module.default();
    return module;
  }).catch((error) => {
    loading = null;
    throw error;
  });
  return loading;
}

/** The file to give a friend, as text. */
export async function readingRequest(name, storage = localStorage, load = reader) {
  return (await load()).reading_request(secret(storage), name);
}

/** Checks and keeps a file from a friend. Answers who it is from and when it ends. */
export async function keepPermission(file, storage = localStorage, load = reader) {
  const { check_permission: check, remember_friend: remember, friend_proof: proof } = await load();
  const bytes = new TextEncoder().encode(file);
  const key = secret(storage);
  const { id, from, ends_at_ms: ends, persona } = check(key, bytes);
  if (!/^[0-9a-f]{64}$/.test(persona)) throw new Error("the friend's identity is missing");
  const all = kept(storage);
  all.contacts ??= {};
  all.contacts[persona] = remember(key, bytes, all.contacts[persona]);
  all.permissions[id] = file;
  all.pendingFriends ??= {};
  all.pendingFriends[id] = proof(key, bytes);
  storage.setItem(KEPT, JSON.stringify(all));
  return { id, from, ends };
}

/** Queue separately from usable page permissions. Deleting a route does not
 * forget a contact. A reply acknowledges only the exact proof delivered. */
export async function deliverFriends(send, storage = localStorage) {
  let written = 0;
  for (const [id, proof] of Object.entries(kept(storage).pendingFriends ?? {})) {
    try {
      if (await send(proof) !== true) break;
    } catch {
      break; // A closed, unavailable or unapproved Djinn leaves the queue intact.
    }
    const latest = kept(storage);
    if (latest.pendingFriends?.[id] === proof) {
      delete latest.pendingFriends[id];
      storage.setItem(KEPT, JSON.stringify(latest));
      written++;
    }
  }
  return written;
}

/** Forgets the permissions that the list no longer names. */
export function forgetPermissionsNotIn(list, storage = localStorage) {
  if (storage.getItem(KEPT) === null) return;
  const all = kept(storage);
  for (const id of Object.keys(all.permissions)) {
    if (!list.includes(`friend:${id}`)) delete all.permissions[id];
  }
  storage.setItem(KEPT, JSON.stringify(all));
}

/** Reads one page through a friend's computer. */
export async function readThroughFriend({ permission, request }, maxBytes, signal, storage = localStorage, load = reader) {
  const file = kept(storage).permissions[permission];
  if (!file) throw new Error("this browser no longer has that friend's permission");
  signal?.throwIfAborted();
  const stopped = new Promise((_, reject) => {
    signal?.addEventListener("abort", () => reject(new Error("the read was stopped")), { once: true });
  });
  const read = load().then((module) =>
    module.read_through_friend(secret(storage), new TextEncoder().encode(file), request, maxBytes));
  return Promise.race([read, stopped]);
}
