// Whether all tests passed for a finished version (.github/workflows/stable.yml). A beta has main's quick check only (gate.mjs).
//   node tools/release/tested.mjs is               for GITHUB_OUTPUT: whether the version that is here is a finished one that isn't released, or is from this commit
//   node tools/release/tested.mjs <tag> <commit>   waits until all of them passed for this commit. Exits 1 when they didn't
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { gh } from "./gate.mjs";
import { isBeta, REPO, tagOf, versionOf } from "./names.mjs";

/** How the job in stable.yml that runs all tests is called. GitHub puts it before the name of each. */
const FULL = "full / ";
/** How often it looks, and how long the run may take to be there at all, in ms. */
const [EVERY, BEGINS] = [20_000, 5 * 60_000];

/**
 * What the runs for a commit say: undefined while nobody knows yet, "" when all passed, or else why not. `jobsOf` gives the jobs of a run.
 * One that ran none of the tests, because the version was no finished one then, says nothing good.
 */
export function saidOf(runs, jobsOf) {
  const [run] = runs;
  if (run?.status !== "completed") return undefined;
  if (run.conclusion !== "success") return `all tests say "${run.conclusion}": ${run.html_url}`;
  const all = jobsOf(run).filter((job) => job.name.startsWith(FULL));
  const isGood = all.length > 0 && all.every((job) => job.conclusion === "success");
  return isGood ? "" : `the tests were left out: ${run.html_url}`;
}

function isStable() {
  const { version } = JSON.parse(readFileSync("package.json", "utf8"));
  if (isBeta(version)) return false;
  const said = execFileSync("git", ["ls-remote", "origin", `refs/tags/${tagOf(version)}`], { encoding: "utf8" });
  return isFor(said, process.env.GITHUB_SHA);
}

/** `tag`: what git says of the version's tag, nothing when there is none. When the tag is on this commit, the tests are being run again. */
export const isFor = (tag, commit) => tag.trim() === "" || tag.split(/\s/)[0] === commit;

async function passed(commit) {
  const api = (path) => JSON.parse(gh("api", `repos/${REPO}/actions/${path}`));
  const path = `workflows/stable.yml/runs?head_sha=${commit}&branch=main&event=push`;
  const start = Date.now();
  for (;;) {
    try {
      const runs = api(path).workflow_runs;
      if (runs.length === 0 && Date.now() - start > BEGINS) return "the run of all tests never began (stable.yml)";
      const said = saidOf(runs, (run) => api(`runs/${run.id}/jobs?per_page=100`).jobs);
      if (said !== undefined) return said;
    } catch ({ message }) {
      // GitHub didn't answer, which says nothing of the tests. How long this goes on is the job's to say.
      console.error(message);
    }
    await sleep(EVERY);
  }
}

if (import.meta.main) {
  const [tag, commit] = process.argv.slice(2);
  if (tag === "is") console.log(`stable=${isStable()}`);
  else if (isBeta(versionOf(tag))) console.log(`${tag} is a beta, which main's quick check is enough for`);
  else {
    const wrong = await passed(commit);
    if (wrong) {
      console.error(`::error::${wrong}`);
      process.exit(1);
    }
    console.log(`all tests passed for ${tag}`);
  }
}
