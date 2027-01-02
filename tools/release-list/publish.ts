#!/usr/bin/env bun
// Add every signed release GitHub has and the list lacks (docs/releases.md,
// "The list of signed releases"), for publish.yml. A release missed once, or
// made by an older tag's workflow, comes with the next one.
//
//   tools/release-list/publish.ts ADDRESS            add them, in a job
//   tools/release-list/publish.ts ADDRESS --dry-run  print them
import website from "../../website/release-index.js";
import { GitHub } from "./github.ts";
import { Manifests } from "./manifest.ts";
import { Publisher } from "./publisher.ts";

const [list, flag] = Bun.argv.slice(2);
if (!list) throw new Error("release-list: which list?");
const keys = `${import.meta.dir}/../../nixos/keys`;
const pems = [...new Bun.Glob("release-signing*.pem").scanSync(keys)].map((name) => Bun.file(`${keys}/${name}`).text());
const manifests = await Manifests.withKeys(await Promise.all(pems));
const publisher = new Publisher(new GitHub(process.env), manifests, list, website.CHANNELS);

const missing = await publisher.missing();
if (flag === "--dry-run") console.log(JSON.stringify(missing));
else {
  const refused = await publisher.add(missing, "losos-desktop-releases");
  if (refused.length > 0) throw new Error(`release-list: not added:\n${refused.join("\n")}`);
}
