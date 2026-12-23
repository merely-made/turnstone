import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { people } from "./people_harness.mjs";

const [binary, djinn, custodian, seeder, pagePath, outPath] = process.argv.slice(2).map((path) => resolve(path));
if (!outPath) {
  console.error("usage: run_live_link.mjs TURNSTONE DJINN COOP_FIXTURE_CUSTODIAN COOP_EXISTING_GRAPH CLIP_PAGE_DIR NEW_OUT_DIR");
  process.exit(2);
}
const domain = "live-link";
const { site, startIdentity, run, until, stop } = await people({ binary, djinn, custodian, pagePath, outPath });
const seed = (args, env) => JSON.parse(execFileSync(seeder, args, { env, encoding: "utf8", timeout: 90_000 }));

try {
  const owner = await startIdentity("", {
    grants: [seed(["grant", "turnstone", domain]), seed(["grant"])],
    graphs: true,
  });
  await startIdentity("-ben");
  await startIdentity("-eve");
  const { chosen } = seed(["seed", domain], owner.env);
  const card = { TURNSTONE_SCENARIO_KEY_CARD: join(outPath, "Ben.keycard") };
  await run("card-ben", "key_card_save.scn", card, "-ben");

  const joined = join(outPath, "joined");
  const ended = join(outPath, "ended");
  const invitation = join(outPath, "invitation");
  const sharing = run("owner", "live_link_owner.scn", { ...card, LIVE_GRAPH: chosen, LIVE_JOINED: joined,
    LIVE_ENDED: ended, TURNSTONE_SCENARIO_INVITATION: invitation }, "", `mere://resident/${domain}`);
  let failed;
  sharing.catch((error) => { failed = error; });
  const captured = (name, image) => until(`${name} to show ${image}`, () => {
    if (failed) throw failed;
    return existsSync(join(outPath, name, "capture", `${image}.png`));
  });
  await captured("owner", "shared");
  const link = readFileSync(join(site, "link.txt"), "utf8");
  const { ticket } = JSON.parse(readFileSync(join(invitation, "contact.json"), "utf8"));
  if (!ticket) throw new Error("the invitation has no way to reach the owner");
  for (const file of readdirSync(site)) {
    if (readFileSync(join(site, file)).includes(ticket)) throw new Error(`${file} shows how to reach the owner`);
  }

  await run("refused", "named_folder_refused.scn", { CLIP_LINK: link }, "-eve");
  const guest = { CLIP_LINK: link, TURNSTONE_ROOT: join(outPath, "ben-profile") };
  const joining = run("join", "live_link_join.scn", guest, "-ben");
  joining.catch((error) => { failed = error; });
  await captured("join", "joined");
  writeFileSync(joined, "joined");
  await joining;
  writeFileSync(ended, "ended");
  await sharing;
  await run("offline", "live_link_offline.scn", { TURNSTONE_ROOT: guest.TURNSTONE_ROOT }, "-ben");
  console.log("live link: pass");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
} finally {
  stop();
}
