import { deliverFriends, readThroughFriend } from "./extension-friend.js";

const HOST = "org.mere.graphshell";
const CONNECT_SCHEMA = "mere.graphshell/browser-connect/v1";
const SIGN_WAIT_MS = 30_000;
const OWN_COMPUTERS_WAIT_MS = 40_000;
const MISSING = "Djinn is not running on this computer, or is not set up for this browser";

function encode(bytes) {
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

function decode(text) {
  const binary = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

function joined(parts, size) {
  const whole = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}

const browserApi = () => globalThis.browser ?? globalThis.chrome;

/** Resolves to this computer's name, or null from a Djinn too old to say, once it has admitted this browser. */
export function reachDevice(signal, api = browserApi()) {
  return converse(null, 0, signal, api);
}

/** Reads one page through this computer. Each read has its own connection, closed when it ends or stops. */
export function readThroughDevice(request, maxBytes, signal, api = browserApi()) {
  return converse({ type: "read_page", id: 1, request }, maxBytes, signal, api);
}

/** Gets the key to one restricted link from its lock. The reader's own key stays on this computer. */
export function unlockThroughDevice(lock, maxBytes, signal, api = browserApi()) {
  return converse({ type: "unlock_link", id: 1, lock: encode(lock) }, maxBytes, signal, api);
}

/** Asks this computer to sign one clip. The answer is JSON bytes: the clip's address and its file. */
export function signThroughDevice(clip, maxBytes, signal, api = browserApi(), waitMs = SIGN_WAIT_MS) {
  return converse({ type: "sign_clip", id: 1, clip: JSON.parse(clip) }, maxBytes, signal, api, waitMs);
}

/** Leaves one clip with the person's other computers. The answer is JSON bytes: the names of those that took it. */
export function keepThroughDevice(clip, maxBytes, signal, api = browserApi()) {
  const { address, file } = JSON.parse(clip);
  return converse({ type: "keep_clip", id: 1, address, file }, maxBytes, signal, api, OWN_COMPUTERS_WAIT_MS);
}

/** Reads one clip's file from this computer or the person's others. */
export function heldThroughDevice(address, maxBytes, signal, api = browserApi()) {
  return converse({ type: "read_clip", id: 1, address }, maxBytes, signal, api, OWN_COMPUTERS_WAIT_MS);
}

/** The native end must advertise a separate write-only approval before any
 * proof leaves this browser. It checks the approval again when writing. */
export function handOffFriends(storage = localStorage, api = browserApi()) {
  return deliverFriends((proof) => converse(
    { type: "write_friend", id: 1, proof }, 0, undefined, api, OWN_COMPUTERS_WAIT_MS,
  ), storage);
}

function converse(question, maxBytes, signal, api, waitMs = 0) {
  return new Promise((resolve, reject) => {
    if (!api?.runtime?.connectNative) {
      reject(new Error("this page cannot reach the computer it runs on"));
      return;
    }
    if (signal?.aborted) {
      reject(new Error("the read was stopped"));
      return;
    }
    const port = api.runtime.connectNative(HOST);
    const parts = [];
    let size = 0;
    let connected = false;
    let ended = false;
    let timer = null;
    const end = (settle, value) => {
      if (ended) return;
      ended = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", stop);
      port.disconnect();
      settle(value);
    };
    const fail = (problem) => end(reject, new Error(problem));
    const stop = () => fail("the read was stopped");
    signal?.addEventListener("abort", stop);
    if (waitMs) timer = setTimeout(() => fail("this computer took too long to answer"), waitMs);
    port.onDisconnect.addListener(() => {
      void api.runtime.lastError;
      fail(connected ? "the connection to this computer closed" : MISSING);
    });
    port.onMessage.addListener((message) => {
      if (ended) return;
      switch (message?.type) {
        case "challenge":
          port.postMessage({
            type: "connect",
            schema: CONNECT_SCHEMA,
            host_nonce: message.challenge.host_nonce,
            client_nonce: encode(crypto.getRandomValues(new Uint8Array(32))),
          });
          break;
        case "connected":
          connected = true;
          if (question === null) {
            end(resolve, message.computer ?? null);
            return;
          }
          if (question.type === "write_friend" && message.friend_writes !== true) {
            end(resolve, false);
            return;
          }
          port.postMessage(question);
          break;
        case "friend_written":
          end(resolve, connected && question?.type === "write_friend" && message.id === question.id);
          break;
        case "friend_not_written":
          end(resolve, false);
          break;
        case "page_part": {
          const part = decode(message.bytes);
          size += part.length;
          if (size > maxBytes) {
            fail("the answer is over the size limit");
            return;
          }
          parts.push(part);
          if (message.last) end(resolve, joined(parts, size));
          break;
        }
        case "link_key": {
          const key = decode(message.key);
          if (key.length > maxBytes) fail("the answer is over the size limit");
          else end(resolve, key);
          break;
        }
        case "signed_clip": {
          const { address, file } = message;
          const answer = new TextEncoder().encode(JSON.stringify({ address, file }));
          if (answer.length > maxBytes) fail("the answer is over the size limit");
          else end(resolve, answer);
          break;
        }
        case "clip_kept":
          end(resolve, new TextEncoder().encode(JSON.stringify(message.devices)));
          break;
        case "clip_not_kept":
        case "clip_not_found":
        case "page_unread":
        case "link_locked":
        case "clip_unsigned":
          fail(message.problem);
          break;
        default:
          fail(message?.message ?? "this computer sent an answer this browser does not know");
      }
    });
  });
}

globalThis.graphshellDevice = {
  read: (request, maxBytes, signal) => readThroughDevice(JSON.parse(request), maxBytes, signal),
  unlock: (lock, maxBytes, signal) => unlockThroughDevice(lock, maxBytes, signal),
  friend: (question, maxBytes, signal) => readThroughFriend(question, maxBytes, signal),
  sign: (clip, maxBytes, signal) => signThroughDevice(clip, maxBytes, signal),
  keep: (clip, maxBytes, signal) => keepThroughDevice(clip, maxBytes, signal),
  held: (address, maxBytes, signal) => heldThroughDevice(address, maxBytes, signal),
};
