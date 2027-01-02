// Browser boundary gate. The editor callback here records each owner
// request. The packaged Turnstone test separately checks the actual draft.
import { createServer } from 'node:http';
import { readFile, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { extname, join } from 'node:path';
import assert from 'node:assert/strict';

const { chromium } = createRequire(import.meta.url)('playwright-core');
const root = fileURLToPath(new URL('../', import.meta.url));
const output = process.env.AUTHORING_OUTPUT;
const source = process.env.AUTHORING_JOINT_COMPONENT;
if (!source) throw Error('Set AUTHORING_JOINT_COMPONENT to the compiled joint Wasm file');
if (output) await mkdir(output, {recursive: true});
const types = {'.js':'text/javascript', '.mjs':'text/javascript', '.html':'text/html',
  '.css':'text/css', '.wasm':'application/wasm'};
let offline = false;
const requests = [];
const server = createServer(async ({url}, res) => {
  if (offline) { requests.push(url); res.writeHead(503).end(); return; }
  if (url === '/') { res.writeHead(200, {'Content-Type':'text/html'}).end('<title>Notebook boundary</title>'); return; }
  if (url !== '/joint-window.js' && !/^\/pkg\/authoring\/(?:vendor\/)?[\w][\w.-]*$/.test(url)) {
    res.writeHead(404).end(); return;
  }
  try {
    const data = await readFile(join(root,url));
    if (url.endsWith('/execute.mjs')) res.setHeader('Content-Security-Policy',
      "default-src 'none';script-src 'self' blob: 'wasm-unsafe-eval';connect-src 'none';worker-src 'none'");
    if (url.endsWith('/translate.mjs')) res.setHeader('Content-Security-Policy',
      "default-src 'none';script-src 'self' 'wasm-unsafe-eval';connect-src 'self';worker-src 'none'");
    res.writeHead(200, {'Content-Type':types[extname(url)] ?? 'application/octet-stream',
      'Content-Length':data.length, 'Cache-Control':'no-store'}).end(data);
  } catch { res.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0,'127.0.0.1',resolve));
let browser;
try {
  browser = await chromium.launch({executablePath:process.env.CHROME,headless:true});
  const context = await browser.newContext({viewport:{width:1024,height:790}});
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror',err => errors.push(err.message));
  await page.goto('http://127.0.0.1:' + server.address().port + '/');
  await page.evaluate(async () => {
    const { reviewNote } = await import('./joint-window.js');
    window.launch = stale => {
      window.gates = [];
      window.result = reviewNote(JSON.stringify({
        contextName:'Field notes', draftName:'Garden', context:'The pear tree', selection:'雪 and rain   ',
      }), (stage, replacement, reply) => {
        gates.push({stage,replacement});
        if (stale === 'lost' && stage === 'submit') throw Error('Recipient stopped');
        reply(stage !== stale);
      });
    };
  });
  const frame = page.frameLocator('dialog iframe');
  const press = text => frame.getByRole('button',{name:text, exact:true}).click();
  const result = () => page.evaluate(() => window.result);
  await page.evaluate(() => launch(null));
  await frame.getByText('Available offline').waitFor();
  await press('Cancel');
  assert.match(await result(),/unchanged/);
  await page.waitForLoadState('networkidle');
  offline = true;
  await context.setOffline(true);
  for (const mode of ['cancel','changed','decline','prebuilt','raw','stale','lost']) {
    await page.evaluate(mode => launch(mode === 'stale' ? 'before-submit' :
      mode === 'changed' ? 'before-disclosure' : mode === 'lost' ? 'lost' : null),mode);
    await frame.getByText('Available offline').waitFor();
    if (mode === 'raw') await frame.locator('#file').setInputFiles(source);
    await press('Review access');
    await frame.getByText('Allow once').waitFor();
    const material = await frame.locator('#material').textContent();
    assert.match(material,/Context: Field notes.*read only.*The pear tree.*Draft: Garden.*editable/s);
    if (mode === 'raw' && output) await page.screenshot({path:join(output,'notebook-access.png')});
    if (mode === 'cancel') await press('Cancel');
    else {
      await press('Allow once');
      if (mode !== 'changed') {
        await frame.getByText('Apply to draft').waitFor();
        assert.deepEqual(await frame.locator('#material pre').allTextContents(),['"雪 and rain   "','\"雪 and rain\"']);
        if (mode === 'raw' && output) await page.screenshot({path:join(output,'notebook-review.png')});
        await press(mode === 'decline' ? 'Cancel' : 'Apply to draft');
      }
    }
    const status = await result();
    const calls = await page.evaluate(() => gates);
    const submits = calls.filter(g => g.stage === 'submit');
    if (['raw','prebuilt','lost'].includes(mode)) {
      assert.match(status,mode === 'lost' ? /unconfirmed/ : /Applied to the draft/);
      assert.deepEqual(submits,[{stage:'submit',replacement:'雪 and rain'}]);
      assert.deepEqual(calls.map(c => c.stage),['before-consent','before-consent',
        'before-disclosure','before-disclosure','before-review','before-review',
        'preflight','before-submit','submit']);
      assert.deepEqual(calls.slice(-3).map(c => c.replacement),Array(3).fill('雪 and rain'));
    } else {
      assert.equal(submits.length,0);
      assert.match(status,/changed|unchanged|stale/i);
    }
    console.log(mode + ': ' + status);
  }
  assert.deepEqual(errors,[]);
  assert.deepEqual(requests,[]);
  console.log(browser.version() + ': no requests reached the server after disconnect');
} finally {
  await browser?.close();
  server.close();
}
