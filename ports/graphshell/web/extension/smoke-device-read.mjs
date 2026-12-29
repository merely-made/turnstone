import assert from "node:assert/strict";
import {
  handOffFriends, heldThroughDevice, keepThroughDevice, reachDevice, readThroughDevice, signThroughDevice, unlockThroughDevice,
} from "../extension-device.js";
import { forgetPermissionsNotIn, keepPermission, readThroughFriend } from "../extension-friend.js";
import { withDevice, withFriend } from "../extension-smolweb.js";

function listeners() {
  const held = [];
  return { addListener: (listener) => held.push(listener), send: (value) => held.forEach((listener) => listener(value)) };
}

function computer(answer) {
  const sent = [];
  const port = {
    onMessage: listeners(),
    onDisconnect: listeners(),
    closed: 0,
    disconnect() { this.closed += 1; },
    postMessage(message) {
      sent.push(message);
      queueMicrotask(() => answer(message, port));
    },
  };
  const api = {
    runtime: {
      connectNative(name) {
        assert.equal(name, "org.mere.graphshell");
        queueMicrotask(() => answer(null, port));
        return port;
      },
    },
  };
  return { api, port, sent };
}

const base64 = (text) => Buffer.from(text).toString("base64url");
const request = { version: 1, url: "gopher://example.test/", max_bytes: 100 };
const admitted = (then) => (message, port) => {
  if (message === null) port.onMessage.send({ type: "challenge", challenge: { host_nonce: "h" } });
  else if (message.type === "connect") port.onMessage.send({ type: "connected" });
  else then(message, port);
};

{
  const { api, port, sent } = computer(admitted((message, port) => {
    port.onMessage.send({ type: "page_part", id: message.id, bytes: base64("first "), last: false });
    port.onMessage.send({ type: "page_part", id: message.id, bytes: base64("sec\u00f6nd"), last: true });
  }));
  const read = await readThroughDevice(request, 100, undefined, api);
  assert.equal(new TextDecoder().decode(read), "first sec\u00f6nd");
  assert.deepEqual(sent.map((message) => message.type), ["connect", "read_page"]);
  assert.equal(sent[0].host_nonce, "h");
  assert.equal(Buffer.from(sent[0].client_nonce, "base64url").length, 32);
  assert.deepEqual(sent[1].request, request);
  assert.equal(port.closed, 1);
}

for (const [answer, expected] of [
  [(_, port) => port.onDisconnect.send(), /Djinn is not running on this computer, or is not set up for this browser/],
  [admitted((_, port) => port.onDisconnect.send()), /connection to this computer closed/],
  [admitted((message, port) => port.onMessage.send({ type: "page_unread", id: message.id, problem: "busy" })), /^Error: busy$/],
  [admitted((message, port) => port.onMessage.send({ type: "page_part", id: message.id, bytes: base64("x".repeat(101)), last: true })), /over the size limit/],
  [admitted((_, port) => port.onMessage.send({ type: "failure", message: "locked" })), /^Error: locked$/],
]) {
  const { api, port } = computer(answer);
  await assert.rejects(readThroughDevice(request, 100, undefined, api), expected);
  assert.equal(port.closed, 1);
}

{
  const stop = new AbortController();
  const { api, port } = computer(admitted(() => stop.abort()));
  await assert.rejects(readThroughDevice(request, 100, stop.signal, api), /stopped/);
  assert.equal(port.closed, 1);
}

{
  const { api, port, sent } = computer(admitted(() => assert.fail("nothing was asked for")));
  await reachDevice(undefined, api);
  assert.deepEqual(sent.map((message) => message.type), ["connect"]);
  assert.equal(port.closed, 1);
}

{
  const { api, port, sent } = computer(admitted((message) => {
    port.onMessage.send({ type: "link_key", id: message.id, key: base64("k".repeat(32)) });
  }));
  const key = await unlockThroughDevice(new Uint8Array([1, 2, 255]), 32, undefined, api);
  assert.equal(new TextDecoder().decode(key), "k".repeat(32));
  assert.deepEqual(sent.map((message) => message.type), ["connect", "unlock_link"]);
  assert.deepEqual([...Buffer.from(sent[1].lock, "base64url")], [1, 2, 255]);
  assert.equal(port.closed, 1);
}

for (const [answer, expected] of [
  [{ type: "link_locked", id: 1, problem: "it does not name you" }, /^Error: it does not name you$/],
  [{ type: "link_key", id: 1, key: base64("k".repeat(33)) }, /over the size limit/],
]) {
  const { api, port } = computer(admitted((_, port) => port.onMessage.send(answer)));
  await assert.rejects(unlockThroughDevice(new Uint8Array(1), 32, undefined, api), expected);
  assert.equal(port.closed, 1);
}

{
  const clip = { version: 1, source_url: "https://garden.example/", knot_body: "Mind the bins.\n" };
  const signed = { address: "knot://key/clip", file: base64("file") };
  const { api, port, sent } = computer(admitted((message) => {
    port.onMessage.send({ type: "signed_clip", id: message.id, ...signed });
  }));
  const answer = await signThroughDevice(JSON.stringify(clip), 1000, undefined, api);
  assert.deepEqual(JSON.parse(new TextDecoder().decode(answer)), signed);
  assert.deepEqual(sent[1], { type: "sign_clip", id: 1, clip });
  assert.equal(port.closed, 1);
  await assert.rejects(signThroughDevice(JSON.stringify(clip), 10, undefined, api), /over the size limit/);
}

{
  const { api } = computer(admitted((_, port) => {
    port.onMessage.send({ type: "clip_unsigned", id: 1, problem: "your vault is locked" });
  }));
  await assert.rejects(signThroughDevice("{}", 1000, undefined, api), /^Error: your vault is locked$/);
}

{
  const { api, port } = computer(admitted(() => {}));
  await assert.rejects(signThroughDevice("{}", 1000, undefined, api, 20), /took too long/);
  assert.equal(port.closed, 1);
}

{
  const clip = { address: "knot://key/clip", file: base64("file") };
  const { api, sent } = computer(admitted((message, port) => {
    if (message.type === "keep_clip") port.onMessage.send({ type: "clip_kept", id: 1, devices: ["Desk"] });
    else port.onMessage.send({ type: "page_part", id: 1, bytes: clip.file, last: true });
  }));
  const kept = await keepThroughDevice(JSON.stringify(clip), 1000, undefined, api);
  assert.deepEqual(JSON.parse(new TextDecoder().decode(kept)), ["Desk"]);
  assert.deepEqual(sent[1], { type: "keep_clip", id: 1, ...clip });
  const held = await heldThroughDevice(clip.address, 1000, undefined, api);
  assert.equal(new TextDecoder().decode(held), "file");
  assert.deepEqual(sent[3], { type: "read_clip", id: 1, address: clip.address });
}

for (const [ask, type] of [
  [(api) => keepThroughDevice("{}", 1000, undefined, api), "clip_not_kept"],
  [(api) => heldThroughDevice("knot://key/clip", 1000, undefined, api), "clip_not_found"],
]) {
  const { api, port } = computer(admitted((_, port) => port.onMessage.send({ type, id: 1, problem: "none answered" })));
  await assert.rejects(ask(api), /^Error: none answered$/);
  assert.equal(port.closed, 1);
}

await assert.rejects(readThroughDevice(request, 100, undefined, { runtime: {} }), /cannot reach/);

{
  const own = '[[gateways]]\nname = "This computer"\noperator = "you"\nendpoint = "device:"\n';
  const other = '[[gateways]]\nname = "Two"\n';
  assert.equal(withDevice("gateways = []\n"), own);
  assert.equal(withDevice(`clip_hosts = []\n${other}`), `clip_hosts = []\n${own}\n${other}`);
  assert.equal(withDevice(`clip_hosts = []\ngateways = []\n`), `clip_hosts = []\n${own}`);
}

{
  const own = '[[gateways]]\nname = "This computer"\noperator = "you"\nendpoint = "device:"\n';
  const bea = { id: "ab", from: 'Bea "B"' };
  const friend = '[[gateways]]\nname = "Bea \\"B\\""\noperator = "a friend"\nendpoint = "friend:ab"\n';
  assert.equal(withFriend("gateways = []\n", bea), friend);
  assert.equal(withFriend(own, bea).trim(), `${own}\n${friend}`.trim());
  assert.equal(withFriend(friend, bea), friend);
}

{
  const held = new Map();
  const storage = { getItem: (key) => held.get(key) ?? null, setItem: (key, value) => held.set(key, value) };
  const used = [];
  const load = async () => ({
    check_permission: (secret, file) => {
      used.push(secret);
      if (file.length === 0) throw new Error("not a permission");
      return { id: "ab", from: "Bea", ends_at_ms: 5, persona: "12".repeat(32) };
    },
    friend_proof: () => "checked public proofs",
    remember_friend: (secret, file, previous) => {
      assert.equal(secret.length, 32);
      assert.equal(new TextDecoder().decode(file), "file");
      return JSON.stringify([...(previous ? JSON.parse(previous) : []), "machine"]);
    },
    read_through_friend: async (secret, file, request, maxBytes) => {
      used.push(secret);
      return [new TextDecoder().decode(file), ...request, maxBytes];
    },
  });
  await assert.rejects(keepPermission("", storage, load), /not a permission/);
  assert.deepEqual(await keepPermission("file", storage, load), { id: "ab", from: "Bea", ends: 5 });
  const question = { permission: "ab", request: [1, 2] };
  assert.deepEqual(await readThroughFriend(question, 9, undefined, storage, load), ["file", 1, 2, 9]);
  assert.equal(used[0].length, 32);
  assert.deepEqual(used[0], used[2]);
  const stuck = async () => ({ read_through_friend: () => new Promise(() => {}) });
  const stop = new AbortController();
  const waiting = readThroughFriend(question, 9, stop.signal, storage, stuck);
  stop.abort();
  await assert.rejects(waiting, /stopped/);
  await keepPermission("file", storage, load);
  const contacts = () => JSON.parse(storage.getItem("graphshell.friend.v1")).contacts;
  assert.deepEqual(Object.keys(contacts()), ["12".repeat(32)]);
  assert.deepEqual(JSON.parse(contacts()["12".repeat(32)]), ["machine", "machine"]);
  const rejected = async () => ({ ...await load(), remember_friend() { throw new Error("wrong proof"); } });
  await assert.rejects(keepPermission("file", storage, rejected), /wrong proof/);
  assert.deepEqual(JSON.parse(contacts()["12".repeat(32)]), ["machine", "machine"]);
  forgetPermissionsNotIn("friend:ab", storage);
  assert.equal((await readThroughFriend(question, 9, undefined, storage, load)).length, 4);
  forgetPermissionsNotIn("", storage);
  const denied = computer(admitted(() => assert.fail("sent without approval")));
  assert.equal(await handOffFriends(storage, denied.api), 0);
  assert.deepEqual(denied.sent.map(m => m.type), ["connect"]);
  const deliver = (id) => computer((m, port) => {
    if (!m) port.onMessage.send({ type: "challenge", challenge: { host_nonce: "h" } });
    else if (m.type === "connect") port.onMessage.send({ type: "connected", friend_writes: true });
    else port.onMessage.send({ type: "friend_written", id });
  });
  assert.equal(await handOffFriends(storage, deliver(2).api), 0, "wrong receipt");
  const approved = deliver(1);
  assert.equal(await handOffFriends(storage, approved.api), 1);
  assert.deepEqual(approved.sent[1], { type: "write_friend", id: 1, proof: "checked public proofs" });
  assert.equal(await handOffFriends(storage, approved.api), 0, "already acknowledged");
  assert.deepEqual(Object.keys(contacts()), ["12".repeat(32)]);
  await assert.rejects(readThroughFriend(question, 9, undefined, storage, load), /no longer has/);
}
console.log("device read smoke passed");
