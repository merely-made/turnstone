import { BrowserAuthoring } from './authoring.mjs';
import { jointTool } from './catalog.mjs';
import { after } from './draft.mjs';
import { offline } from './availability.mjs';

const $ = id => document.getElementById(id);
const host = new BrowserAuthoring();
const closed = Promise.withResolvers();
const stop = new AbortController();
let finish, submitting = false;

void offline($('offline'));
window.cancelNoteEdit = () => {
  if (submitting) return;
  stop.abort();
  finish?.(false);
  closed.resolve('Cancelled. Draft unchanged.');
};
$('cancel').onclick = window.cancelNoteEdit;
document.addEventListener('keydown', e => { if (e.key === 'Escape') window.cancelNoteEdit(); });
$('file').onchange = () => {
  const input = $('file').files[0];
  $('tool').length = 1;
  if (input) $('tool').add(new Option(input.name, 'local', true, true));
};

function show(name, value) {
  const heading = document.createElement('h2');
  heading.textContent = name;
  const source = document.createElement('pre');
  source.textContent = JSON.stringify(value);
  $('material').append(heading, source);
}
function ask(message, yes) {
  const answer = Promise.withResolvers();
  finish = answer.resolve;
  $('status').textContent = message;
  $('next').textContent = yes;
  $('next').disabled = false;
  $('next').onclick = () => {
    $('next').disabled = true;
    finish(true);
  };
  return answer.promise;
}

async function run(data, owner) {
  const { signal } = stop;
  const check = (stage, replacement = '') => new Promise((resolve, reject) => {
    const timeout = setTimeout(() => reject(Error('The editor did not confirm its state')), 15000);
    owner(stage, replacement, ok => { clearTimeout(timeout); resolve(ok === true); });
  });
  if (!await ask('Only the two selections will be shared. You will see the exact combination before the tool runs.',
    'Review access')) return;
  $('choose').hidden = true;
  $('status').textContent = 'Opening the local tool…';
  const local = $('tool').selectedIndex === 1;
  const handle = local ? await host.importComponent('joint', $('file').files[0], { signal })
    : await host.admitPrebuilt(jointTool, await (await fetch(jointTool.path, {signal})).arrayBuffer());
  const snapshot = { windows: [data.selection] };
  const targets = [
    { key: 'context', name: 'Context: ' + data.contextName, writable: false, role: 'text',
      snapshot: { windows: [data.context] }, check: ({stage}) => check(stage) },
    { key: 'selection', name: 'Draft: ' + data.draftName, writable: true, role: 'text',
      snapshot, async check({stage, operations}) {
        const live = await check(stage, operations ? after('text', snapshot, operations) : '');
        return live || {state: 'stale', detail: 'The draft or context changed'};
      },
      async submit({ operations }) {
        const text = after('text', snapshot, operations);
        return {state: await check('submit', text) ? 'applied' : 'stale'};
      } },
  ];
  const review = await host.proposeJoint(handle, targets, {
    signal, authorize: h => h === handle,
    consent({command, targets}) {
      $('identity').textContent = $('tool').selectedOptions[0].text + ' · ' + command +
        '\nSHA-256: ' + handle.componentDigest;
      for (const target of targets) show(target.name + (target.writable ? ' · editable' : ' · read only'),
        target.view.windows[0]);
      return ask('The tool can use either selection in its proposed draft edit. Allow this combination only once?',
        'Allow once');
    },
  });
  const groups = review.groups;
  if (!groups.length) return 'The tool proposed no changes.';
  const [change] = groups;
  if (groups.length !== 1 || change.slot !== 1) throw Error('The proposed target is not this draft');
  const next = after('text', targets[1].snapshot, change.operations);
  $('material').replaceChildren();
  show(change.name + ' · current selection', data.selection);
  show('Proposed selection', next);
  if (!await ask('Only this selection changes. Undo is available in the editor. Save remains up to you.',
    'Apply to draft')) {
    review.cancel();
    return;
  }
  submitting = true;
  $('cancel').disabled = true;
  $('status').textContent = 'Checking the original drafts…';
  const [outcome] = await review.submit([change.slot]);
  if (outcome.state === 'applied') return 'Applied to the draft. Use Undo or Save in Knot.';
  if (outcome.state === 'stale') return 'The review is stale. The tool left the draft unchanged.';
  return 'Draft result: ' + outcome.state + '. Check the editor before retrying.';
}

window.reviewNote = async (payload, owner) => {
  const result = run(JSON.parse(payload), owner);
  return Promise.race([closed.promise, result]).catch(e => 'Notebook tool: ' + e.message);
};
