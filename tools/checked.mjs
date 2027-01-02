// Whether a pull request's check passed with exactly the files that are here now: check.yml asks it on main, where nearly every push is a
// pull request that was just tested. Prints `same=true` or `same=false` for GITHUB_OUTPUT.
// The check of a pull request leaves an artifact named after the tree it tested. Whatever goes wrong here, everything runs.
import { execFileSync } from "node:child_process";
import { gh } from "./release/gate.mjs";

/** Only a run of our own check, for a pull request from this repository and not from a fork, says anything. */
export const counts = (run) =>
  run.path === ".github/workflows/check.yml" &&
  run.event === "pull_request" &&
  run.conclusion === "success" &&
  run.head_repository?.id === run.repository.id;

/** Whether one of the artifacts of this name is from such a run. `get` asks GitHub. */
export function isChecked(tree, get) {
  const { artifacts } = get(`actions/artifacts?name=checked-${tree}`);
  return artifacts.some(({ workflow_run }) => counts(get(`actions/runs/${workflow_run.id}`)));
}

if (import.meta.main) {
  let same = false;
  try {
    const tree = execFileSync("git", ["rev-parse", "HEAD^{tree}"], { encoding: "utf8" }).trim();
    const at = `repos/${process.env.GITHUB_REPOSITORY}`;
    same = isChecked(tree, (path) => JSON.parse(gh("api", `${at}/${path}`)));
  } catch (error) {
    console.error(error.message);
  }
  console.log(`same=${same}`);
}
