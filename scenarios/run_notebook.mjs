// Exercise the native Read selection, not the Inspector or a text splice.
import assert from "node:assert/strict";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { people } from "./people_harness.mjs";

const args = process.argv.slice(2);
if (args.length !== 2) throw new Error("usage: run_notebook.mjs TURNSTONE NEW_OUT_DIR");
const [binary, outPath] = args.map(arg => resolve(arg));
const pagePath = fileURLToPath(new URL("../tests/fixtures/notebook/", import.meta.url));
const { run, base, stop } = await people({ binary, outPath, pagePath });

function pinned(folder) {
  const files = readdirSync(folder).filter(name => /^research-.*\.djot$/.test(name));
  assert.equal(files.length, 1);
  return join(folder, files[0]);
}

function checkNote(path, heading, passage) {
  const text = readFileSync(path, "utf8");
  assert.equal(text, `# ${heading}\n\n# Compost\n\n${passage}\n\n[Source](${base}/source.html)\n`);
}

try {
  const blocked = join(outPath, "partial", "evidence");
  mkdirSync(blocked, { recursive: true });
  // Keep artifact custody available but fail the later citation write.
  writeFileSync(join(blocked, "citation-context-v1"), "not a directory");
  await run("partial", "notebook_partial.scn", {});
  checkNote(pinned(join(outPath, "partial", "notes")), "Research note", "Mind the bins");

  const notes = join(outPath, "destinations", "notes");
  mkdirSync(notes, { recursive: true });
  const other = join(notes, "alternate.djot");
  writeFileSync(other, "# Alternate\n\n");
  await run("destinations", "notebook_destinations.scn", { OTHER_NOTE: pathToFileURL(other).href });
  const original = pinned(notes);
  checkNote(other, "Alternate", "Mind the bins");
  checkNote(original, "Research note", "Turn them weekly.");
  const index = join(outPath, "destinations", "evidence", "citation-context-v1");
  const citations = readdirSync(index, { recursive: true })
    .filter(name => name.endsWith(".json"))
    .map(name => JSON.parse(readFileSync(join(index, name), "utf8")));
  assert.equal(citations.length, 2);
  for (const [file, selected] of [[other, "Mind the bins"], [original, "Turn them weekly."]]) {
    const record = citations.find(citation => citation.document_address === pathToFileURL(file).href);
    assert.equal(record.provenance.source_url, base + "/source.html");
    assert.ok(record.provenance.selectors.some(selector => selector.exact === selected));
  }
  const refused = join(outPath, "link-partial", "evidence");
  mkdirSync(refused, { recursive: true });
  writeFileSync(join(refused, "citation-context-v1"), "not a directory");
  await run("link-partial", "notebook_link_partial.scn", {});
  checkNote(pinned(join(outPath, "link-partial", "notes")), "Research note", "Mind the bins");
  await run("linked", "notebook_link.scn", {});
  const text = readFileSync(pinned(join(outPath, "linked", "notes")), "utf8");
  const evidence = join(outPath, "linked", "evidence", "citation-context-v1");
  const files = readdirSync(evidence, { recursive: true }).filter(s => s.endsWith(".json"));
  const rows = files.map(s => JSON.parse(readFileSync(join(evidence,s),"utf8")));
  const citationsAt = rows.filter(row => row.authored_range);
  assert.equal(citationsAt.length, 2);
  const prior = rows.filter(row => row.previous);
  assert.equal(prior.length, 1);
  const later = citationsAt.find(row => row.revision === prior[0].revision);
  const earlier = citationsAt.find(row => row.revision !== prior[0].revision);
  assert.equal(earlier.provenance.selectors.some(s=>s.exact==="Mind the bins"), true);
  assert.equal(later.provenance.selectors.some(s=>s.exact==="Turn them weekly."), true);
  assert.equal(Buffer.from(text).subarray(prior[0].range.start,prior[0].range.end).toString(), earlier.authored_passage);
  assert.equal(text.split("Mind the bins").length, 2);
} finally {
  stop();
}
