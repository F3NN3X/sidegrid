// The first step of a release (.github/workflows/release.yml): whether the commit may be released under this tag.
//   node tools/release/gate.mjs <tag> <commit>
// The tag fits the version everywhere, the changelog has a part about it, and the quick check passed on main for this very commit.
// One that is no beta also needs all tests for it, which run beside the build (tested.mjs).
// And it needs the last night to have been green (nightly.yml): a red one can be run again by hand. Those of the plugins and the themes are counted
// by `npm run release`: the key of this run can't read their repositories.
import { execFileSync } from "node:child_process";
import { globSync, readFileSync } from "node:fs";
import { isBeta, newsOf, REPO, versionOf } from "./names.mjs";

/** What GitHub says can be long: a hundred nights are more than the 1 MB that Node reads of a program when nobody says otherwise. */
const MOST = 64 * 1024 * 1024;
export const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", maxBuffer: MOST });
const MANIFESTS = () => ["desktop/Cargo.toml", ...globSync("crates/*/Cargo.toml")];

/** What is wrong with the files, for this version. */
export function wrongInFiles(version, read = (file) => readFileSync(file, "utf8")) {
  const wrong = [];
  const has = JSON.parse(read("package.json")).version;
  if (has !== version) wrong.push(`package.json has version ${has}`);
  for (const file of MANIFESTS()) {
    const own = /^version = "(.+)"$/m.exec(read(file))?.[1];
    if (own !== version) wrong.push(`${file} has version ${own}`);
  }
  if (!newsOf(read("CHANGELOG.md"), version)) wrong.push(`CHANGELOG.md has no part "## ${version}"`);
  return wrong;
}

/** Whether main's own check passed for a commit: the one that ran because it came to main, and not that of a pull request. */
export function wrongWithCheck(commit) {
  const path = `repos/${REPO}/actions/workflows/check.yml/runs?head_sha=${commit}&branch=main&event=push`;
  const [last] = JSON.parse(gh("api", path)).workflow_runs;
  if (!last) return [`check didn't run on main for ${commit}`];
  const how = last.conclusion ?? last.status;
  return how === "success" ? [] : [`check on main says "${how}" for ${commit}: ${last.html_url}`];
}

/** The packages have nights of their own. Both are private, so only somebody who may read them can count there. */
export const PACKAGES = ["F3NN3X/sidegrid-plugins", "F3NN3X/sidegrid-themes"];

/** Days are GitHub's, which are UTC. */
const dayOf = (run) => run.created_at.slice(0, 10);
const dayBefore = (day) => new Date(Date.parse(day) - 24 * 60 * 60_000).toISOString().slice(0, 10);

/**
 * Whether the last night was green, and was today or yesterday. Of a day with several runs the last one counts: a red night can be run
 * again.
 */
export function wrongWithNights(repo = REPO, api = (path) => JSON.parse(gh("api", path)), now = new Date()) {
  const runs = `repos/${repo}/actions/workflows/nightly.yml/runs?branch=main&per_page=100`;
  const wanted = dayBefore(now.toISOString().slice(0, 10));
  const has = (why) => [`${repo} has no green night, and a finished version needs one: ${why}`];
  for (const run of api(runs).workflow_runs) {
    const day = dayOf(run);
    if (run.status !== "completed") {
      // Run again after it was red, it isn't green yet. A new one hasn't said anything so far.
      if (run.run_attempt > 1) return has(`the one of ${day} is being run again, ${run.html_url}`);
      continue;
    }
    if (day < wanted) break;
    return run.conclusion === "success" ? [] : has(`the one of ${day} says "${run.conclusion}", ${run.html_url}`);
  }
  return has(`none has run on ${wanted}`);
}

if (import.meta.main) {
  const [tag, commit] = process.argv.slice(2);
  const version = versionOf(tag);
  // A beta goes out after a red night too.
  const wrong = [...wrongInFiles(version), ...wrongWithCheck(commit), ...(isBeta(version) ? [] : wrongWithNights())];
  for (const why of wrong) console.error(`::error::${why}`);
  if (wrong.length > 0) process.exit(1);
  console.log(`${tag} may be released`);
}
