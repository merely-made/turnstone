// Use a trusted Graphshell build. Ship only the joint runtime and bindgen,
// in a scope that can cache them without intercepting other product URLs.
import { createHash } from 'node:crypto';
import { readFile, readdir, mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const web = fileURLToPath(new URL('../', import.meta.url));
const runtime = process.argv[2] || resolve(web, '../../../../graphshell/host/crates/script/authoring-host/web');
const dist = join(runtime, 'dist'), out = join(web, 'pkg', 'authoring');
const { jointTool } = await import(pathToFileURL(join(dist, 'catalog.mjs')));
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const assets = {};
await mkdir(join(out, 'vendor'), { recursive: true });
async function add(path, value) {
  const bytes = Buffer.from(value);
  assets[path] = { digest: digest(bytes), length: bytes.length };
  await writeFile(join(out, path), bytes);
}
const bundle = await readFile(join(dist, 'joint.bundle'));
if (jointTool.role !== 'joint' || jointTool.path !== 'joint.bundle' || digest(bundle) !== jointTool.bundleDigest)
  throw Error('Build the Graphshell joint tool and catalog together before packaging');
await add('joint.bundle', bundle);
await add('catalog.mjs', 'export const jointTool = ' + JSON.stringify(jointTool) + ';\n');
for (const path of ['authoring.mjs', 'availability.mjs', 'bounds.mjs', 'bundle.mjs', 'draft.mjs',
  'execute.mjs', 'grant.mjs', 'joint.mjs', 'review.mjs', 'translate.mjs',
  ...(await readdir(join(dist, 'vendor'))).map(name => 'vendor/' + name)]) {
  await add(path, await readFile(join(dist, path)));
}
for (const path of ['index.html', 'review-note.mjs', 'review-note.css'])
  await add(path, await readFile(join(web, 'notebook-tool', path)));
const policy = await readFile(join(runtime, 'offline.js'), 'utf8');
const version = digest(JSON.stringify(assets) + policy);
await writeFile(join(out, 'offline.js'), 'const version = "' + version + '";\nconst assets = ' +
  JSON.stringify(assets) + ';\n' + policy);
console.log('Packaged local notebook tools: ' + Object.keys(assets).length + ' assets, ' +
  Object.values(assets).reduce((sum, asset) => sum + asset.length, 0) + ' bytes, ' + version);
