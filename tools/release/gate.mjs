// The first step of a release (.github/workflows/release.yml): whether the commit may be released under this tag.
//   node tools/release/gate.mjs <tag> <commit>
// The tag fits the version everywhere, the changelog has a part about it, and `check` passed on main for this very commit.
// One that is no beta also needs the last night to have been green (nightly.yml).
import { execFileSync } from "node:child_process";
import { globSync, readFileSync } from "node:fs";
import { isBeta, newsOf, REPO, versionOf } from "./names.mjs";

export const gh = (...args) => execFileSync("gh", args, { encoding: "utf8" });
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

/** Sidegrid's first day with a night. Before it the file of that name was InfoPanel Studio's. */
const FIRST_NIGHT = "2026-12-23";

/** Whether the last night that ran was green. One that skipped itself ran nothing, so it says nothing. */
export function wrongWithNight(api = (path) => JSON.parse(gh("api", path))) {
  const runs = `repos/${REPO}/actions/workflows/nightly.yml/runs?branch=main&created=%3E%3D${FIRST_NIGHT}&per_page=100`;
  for (const run of api(runs).workflow_runs) {
    if (run.status !== "completed") {
      // Run again after it was red, it isn't green yet. A new one hasn't said anything so far.
      if (run.run_attempt > 1) return [`the last night is being run again: ${run.html_url}`];
      continue;
    }
    if (run.conclusion !== "success") return [`the last night says "${run.conclusion}": ${run.html_url}`];
    const { jobs } = api(`repos/${REPO}/actions/runs/${run.id}/jobs?per_page=100`);
    if (jobs.some((job) => job.name === "check" && job.conclusion === "success")) return [];
  }
  return ["no night has run on main"];
}

if (import.meta.main) {
  const [tag, commit] = process.argv.slice(2);
  const version = versionOf(tag);
  // A beta goes out after a red night too.
  const wrong = [...wrongInFiles(version), ...wrongWithCheck(commit), ...(isBeta(version) ? [] : wrongWithNight())];
  for (const why of wrong) console.error(`::error::${why}`);
  if (wrong.length > 0) process.exit(1);
  console.log(`${tag} may be released`);
}
