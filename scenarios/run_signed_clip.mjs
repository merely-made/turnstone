import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { people } from "./people_harness.mjs";

const [binary, djinn, custodian, pagePath, outPath] = process.argv.slice(2).map((path) => resolve(path));
if (!outPath) {
  console.error("usage: run_signed_clip.mjs TURNSTONE DJINN COOP_FIXTURE_CUSTODIAN CLIP_PAGE_DIR NEW_OUT_DIR");
  process.exit(2);
}
const { site, asked, startIdentity, run, stop } = await people({ binary, djinn, custodian, pagePath, outPath });
writeFileSync(join(site, "source.html"),
  "<!doctype html><title>Compost</title><h1>Compost</h1><p>Mind the bins. Turn them weekly.</p>");
const garden = join(outPath, "Garden");
mkdirSync(garden);
writeFileSync(join(garden, "index.md"), "Mind the **bins**.\n");
writeFileSync(join(garden, ".env"), "secret");
const shareGarden = { TURNSTONE_SCENARIO_SHARE_FOLDER: garden };

try {
  await startIdentity();
  await run("share", "signed_clip_share.scn", {}, "");
  const [note] = readdirSync(join(outPath, "share", "notes"));
  const clipped = readFileSync(join(outPath, "share", "notes", note), "utf8");
  if (!clipped.includes("Mind the bins") || clipped.includes("weekly")) throw new Error(`the clip holds ${clipped}`);
  const link = readFileSync(join(site, "link.txt"), "utf8");
  const [file] = readdirSync(site).filter((name) => name.endsWith(".drop"));
  asked.length = 0;
  const reader = join(outPath, "reader");
  mkdirSync(reader);
  await run("open", "signed_clip_open.scn", { CLIP_LINK: link, TURNSTONE_ROOT: reader });
  if (asked.some((name) => name !== file)) throw new Error(`opening asked for ${asked}`);
  const bytes = readFileSync(join(site, file));
  rmSync(join(site, file));
  await run("open-gone", "signed_clip_open.scn", { CLIP_LINK: link, TURNSTONE_ROOT: reader });
  bytes[bytes.length - 3] ^= 1;
  writeFileSync(join(site, file), bytes);
  await run("refused", "signed_clip_refused.scn", { CLIP_LINK: link });
  await run("share-folder", "signed_folder_share.scn", shareGarden, "");
  const folderLink = readFileSync(join(site, "link.txt"), "utf8");
  if (!folderLink.includes("/folder@")) throw new Error(`not a folder link: ${folderLink}`);
  await run("open-folder", "signed_folder_open.scn", { CLIP_LINK: folderLink });

  await startIdentity("-ben");
  await startIdentity("-eve");
  const card = { TURNSTONE_SCENARIO_KEY_CARD: join(outPath, "Ben.keycard") };
  await run("card-ben", "key_card_save.scn", card, "-ben");
  await run("share-named", "named_folder_share.scn", { ...card, ...shareGarden }, "");
  const namedLink = readFileSync(join(site, "link.txt"), "utf8");
  if (namedLink === folderLink) throw new Error("no new link was shared");
  await run("open-named", "named_folder_open.scn", { CLIP_LINK: namedLink }, "-ben");
  await run("refused-named", "named_folder_refused.scn", { CLIP_LINK: namedLink }, "-eve");
  await run("refused-locked", "named_folder_refused.scn", { CLIP_LINK: namedLink });
  console.log("signed clip: pass");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  stop();
}
