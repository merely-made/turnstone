import { readFile, writeFile, mkdir, cp, readdir } from 'node:fs/promises';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join, resolve } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const args = Object.fromEntries(process.argv.slice(2).reduce((pairs, arg, i, all) => (arg.startsWith('--') ? [...pairs, [arg.slice(2), all[i + 1]]] : pairs), []));
for (const need of ['tools', 'out']) if (!args[need]) throw new Error(`--${need} is required`);
if (!args.moot && !(args.pack && args.component)) throw new Error('Pass --pack and --component, or --moot');
const tools = resolve(args.tools);
const out = resolve(args.out);
const { blake3 } = await import(pathToFileURL(join(tools, 'node_modules/@noble/hashes/blake3.js')));
const digest = bytes => Buffer.from(blake3(bytes)).toString('hex');

async function build(packBytes, component, dir, disclosure) {
  const pack = JSON.parse(packBytes.toString('utf8'));
  const part = pack.manifest.parts[0];
  if (pack.manifest.parts.length !== 1 || part.role !== 'wasm-component' || part.blob !== `blake3:${digest(component)}` || part.bytes !== component.length) {
    throw new Error('Build refuses a component that is not the pack’s signed part');
  }
  if (pack.manifest.requested_scopes.length !== 1 || pack.manifest.requested_scopes[0] !== 'power:block-adapter') {
    throw new Error('A block adapter pack asks for power:block-adapter and nothing else');
  }
  const at = join(out, dir);
  await mkdir(join(at, 'generated'), { recursive: true });
  await writeFile(join(at, 'pack.json'), packBytes);
  await writeFile(join(at, 'guest.wasm'), component);
  const jcoPackage = JSON.parse(await readFile(join(tools, 'node_modules/@bytecodealliance/jco/package.json'), 'utf8'));
  const bin = typeof jcoPackage.bin === 'string' ? jcoPackage.bin : jcoPackage.bin.jco;
  await promisify(execFile)(process.execPath, [join(tools, 'node_modules/@bytecodealliance/jco', bin),
    'transpile', join(at, 'guest.wasm'), '--name', 'library', '--instantiation', 'async',
    '--no-wasi-shim', '--no-nodejs-compat', '-o', join(at, 'generated')]);
  const files = {};
  for (const name of await readdir(join(at, 'generated'))) {
    if (/^library(?:\.core[0-9]*)?\.(js|wasm)$/.test(name)) {
      const bytes = await readFile(join(at, 'generated', name));
      files[name] = { hash: digest(bytes), bytes: bytes.length };
    }
  }
  const host_sources = {};
  for (const name of ['verify.mjs', 'wasi.mjs', 'runtime.mjs', 'block_worker.mjs', 'block_adapters.mjs']) {
    host_sources[name] = digest(await readFile(join(here, name)));
  }
  const bindings = JSON.stringify({ jco: jcoPackage.version, component_hash: digest(component), files, host_sources }, null, 2);
  await writeFile(join(at, 'bindings.json'), bindings);
  const packHash = digest(packBytes);
  const prefix = dir ? `${dir}/` : '';
  return {
    name: pack.manifest.name,
    pack_file: `${prefix}pack.json`, pack_hash: packHash,
    component_file: `${prefix}guest.wasm`, generated_dir: `${prefix}generated`,
    bindings_file: `${prefix}bindings.json`, bindings_hash: digest(new TextEncoder().encode(bindings)),
    disclosure: disclosure(packHash),
  };
}

await mkdir(out, { recursive: true });
await cp(join(tools, 'node_modules/@noble/hashes'), join(out, 'noble'), { recursive: true, dereference: true });
for (const name of ['verify.mjs', 'wasi.mjs', 'runtime.mjs', 'block_worker.mjs', 'block_adapters.mjs']) await cp(join(here, name), join(out, name));
const adapters = [];
if (args.moot) {
  const mootDir = resolve(args.moot);
  const disclosed = JSON.parse(await readFile(join(mootDir, 'moot-disclosure.json'), 'utf8'));
  for (const field of ['moot', 'collection', 'revision']) {
    if (typeof disclosed[field] !== 'string' || !disclosed[field]) throw new Error(`The Moot disclosure has no ${field}`);
  }
  for (const entry of disclosed.entries) {
    const packBytes = await readFile(join(mootDir, entry.pack_file));
    if (digest(packBytes) !== entry.pack_hash) throw new Error(`Pack ${entry.name} does not match its disclosed address`);
    const component = await readFile(join(mootDir, entry.component_file));
    if (`blake3:${digest(component)}` !== `blake3:${entry.component_hash}` || component.length !== entry.component_bytes) {
      throw new Error(`Component of ${entry.name} does not match its disclosed address`);
    }
    adapters.push(await build(packBytes, component, `adapters/${entry.pack_hash}`, () => ({ moot: disclosed.moot, collection: disclosed.collection, revision: disclosed.revision, capsules: [] })));
  }
  if (adapters.length === 0) throw new Error('The Moot disclosure lists no block adapters');
} else {
  adapters.push(await build(await readFile(args.pack), await readFile(args.component), '',
    packHash => ({ moot: 'moot:local-test', collection: 'block adapters (local test)', revision: packHash, capsules: [] })));
}
await writeFile(join(out, 'adapters.json'), JSON.stringify({ adapters }, null, 2));
console.log(`Block adapter site built at ${out}; ${adapters.length} adapter(s); ${args.moot ? 'disclosed by Moot' : 'local test disclosure'}`);
