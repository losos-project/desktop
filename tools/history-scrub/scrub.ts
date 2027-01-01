#!/usr/bin/env bun
// Takes agents and bots out of a bare clone's history (docs/ci-agents.md,
// "Contributors").
//
//   tools/history-scrub/scrub.ts REPOSITORY.git MAIN > moved
//
// Prints `old new ref` for each branch that has to move, for `push`.
import { MessageScrub } from "./message.ts";
import { type Listed, People } from "./people.ts";
import { Rewrite } from "./rewrite.ts";

const [repository, main] = Bun.argv.slice(2);
if (!repository || !main) throw new Error("usage: scrub.ts REPOSITORY.git MAIN");
const people = new People((await Bun.file(`${import.meta.dir}/people.json`).json()) as Listed);
for (const { old, now, ref } of new Rewrite(repository, people, new MessageScrub(people)).run(main)) {
  console.log(old, now, ref);
}
