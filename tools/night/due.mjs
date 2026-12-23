// Whether tonight has to run: by the clock only when main has changed since the last green night, and by hand always.
//   node tools/night/due.mjs     says due=true or due=false, also into what the workflow reads
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";

const gh = (path) => JSON.parse(execFileSync("gh", ["api", path], { encoding: "utf8", maxBuffer: 16 * 1024 * 1024 }));

export function isDue({ GITHUB_EVENT_NAME, GITHUB_REPOSITORY, GITHUB_SHA }, api = gh) {
  if (GITHUB_EVENT_NAME !== "schedule") return true;
  const runs = `repos/${GITHUB_REPOSITORY}/actions/workflows/nightly.yml/runs?branch=main&status=success&per_page=1`;
  return api(runs).workflow_runs[0]?.head_sha !== GITHUB_SHA;
}

if (import.meta.main) {
  const line = `due=${isDue(process.env)}`;
  console.log(line);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `${line}\n`);
}
