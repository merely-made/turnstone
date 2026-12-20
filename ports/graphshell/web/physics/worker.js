import init, { PhysicsWorker } from "./graphshell_physics.js";

const FRAME_MS = 1000 / 60;
let core = null;
let timer = null;
const waiting = [];

const post = (bytes) => {
  if (bytes) postMessage(bytes, [bytes.buffer]);
};

const tick = () => {
  timer = null;
  const started = performance.now();
  post(core.interval());
  if (core.is_busy()) schedule(Math.max(0, FRAME_MS - (performance.now() - started)));
};

const schedule = (delay) => {
  if (timer === null) timer = setTimeout(tick, delay);
};

const handle = (data) => {
  post(core.receive(new Uint8Array(data.buffer ?? data)));
  schedule(0);
};

self.onmessage = (event) => {
  if (core) handle(event.data);
  else waiting.push(event.data);
};

try {
  await init();
  core = new PhysicsWorker();
} catch (error) {
  postMessage(`physics worker wasm did not load: ${error?.message ?? error}`);
  throw error;
}
for (const data of waiting.splice(0)) handle(data);
