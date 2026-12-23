import { expect, test } from "vitest";
import { isDue } from "./due.mjs";
import { failedLines, tell } from "./issue.mjs";

const env = {
  GITHUB_EVENT_NAME: "schedule",
  GITHUB_REPOSITORY: "o/r",
  GITHUB_RUN_ID: "7",
  GITHUB_SERVER_URL: "https://github.com",
  GITHUB_SHA: "new",
};

test("a night runs by the clock only when main has changed since the last green one", () => {
  const last = (head_sha) => () => ({ workflow_runs: head_sha ? [{ head_sha }] : [] });
  expect(isDue(env, last("new"))).toBe(false);
  expect(isDue(env, last("old"))).toBe(true);
  expect(isDue(env, last())).toBe(true);
  expect(isDue({ ...env, GITHUB_EVENT_NAME: "workflow_dispatch" }, last("new"))).toBe(true);
});

/** What is written to GitHub for these jobs, with this issue open. */
function written(conclusion, issue) {
  const all = [];
  tell(env, (path, body, method) => {
    if (body) all.push([method ?? "POST", path, body]);
    else if (path.endsWith("/logs")) return "2026-12-24T01:00:00.0Z FAILED  rust tests\n##[error]exit code 1\n";
    else if (path.includes("/jobs?")) return { jobs: [{ id: 1, name: "check", conclusion, html_url: "u" }] };
    else return issue ? [issue] : [];
    return {};
  });
  return all;
}

test("a red night opens one issue, or writes under the open one, and a green one closes it", () => {
  const open = { number: 3, title: "The night of 1 December failed" };
  const [[, path, opened]] = written("failure");
  expect(path).toBe("repos/o/r/issues");
  expect(opened.title).toMatch(/^The night of .+ failed$/);
  expect(opened.body).toContain("FAILED  rust tests");
  expect(written("cancelled", open).map((one) => one[1])).toEqual(["repos/o/r/issues/3/comments"]);
  expect(written("success", open).map((one) => one[0])).toEqual(["POST", "PATCH"]);
  expect(written("success")).toEqual([]);
  // Another's issue with another title is left alone.
  expect(written("success", { number: 4, title: "A bug" })).toEqual([]);
});

test("what failed is told from the step that failed, without what came before it", () => {
  const log = [
    "##[group]Run npm ci",
    "Error: of an earlier step",
    "##[group]Run check",
    "ok",
    "ERROR visible  a",
    "more",
  ];
  expect(failedLines([...log, "##[error]exit code 1", "Error: after"].join("\n"))).toBe(
    "ERROR visible  a\nmore\n##[error]exit code 1",
  );
});
