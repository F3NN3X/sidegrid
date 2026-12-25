import { expect, test } from "vitest";
import { wrongWithNight } from "../release/gate.mjs";
import { isDue } from "./due.mjs";
import { failedLines, tell } from "./issue.mjs";

const env = {
  GITHUB_EVENT_NAME: "schedule",
  GITHUB_REPOSITORY: "o/r",
  GITHUB_RUN_ID: "7",
  GITHUB_SERVER_URL: "https://github.com",
  GITHUB_SHA: "new",
};

test("a night is skipped only when the last one was green and of this commit", () => {
  const last = (head_sha, conclusion) => () => ({ workflow_runs: head_sha ? [{ head_sha, conclusion }] : [] });
  expect(isDue(env, last("new", "success"))).toBe(false);
  // Red after green: the last one counts, not an older green one of the same commit.
  expect(isDue(env, last("new", "failure"))).toBe(true);
  expect(isDue(env, last("new", "cancelled"))).toBe(true);
  expect(isDue(env, last("old", "success"))).toBe(true);
  expect(isDue(env, last())).toBe(true);
  expect(isDue({ ...env, GITHUB_EVENT_NAME: "workflow_dispatch" }, last("new", "success"))).toBe(true);
});

/** GitHub with these runs, the newest first, each with whether its check ran. */
const nights =
  (...runs) =>
  (path) => {
    const id = /runs\/(\d+)\/jobs/.exec(path)?.[1];
    if (id) return { jobs: [{ name: "check", conclusion: runs[id].ran ? "success" : "skipped" }] };
    const since = /created=%3E%3D([\d-]+)/.exec(path)?.[1] ?? "";
    const all = runs.map((run, id) => ({
      id,
      status: "completed",
      conclusion: "success",
      created_at: "2026-12-30T00:23:00Z",
      ...run,
    }));
    return { workflow_runs: all.filter((run) => run.created_at >= since) };
  };

test("a release asks the last night that ran, and neither a skipped one nor InfoPanel Studio's is one", () => {
  const none = ["no night has run on main"];
  const old = { ran: true, created_at: "2026-12-20T23:35:27Z" };
  expect(wrongWithNight(nights())).toEqual(none);
  expect(wrongWithNight(nights({ ran: false }))).toEqual(none);
  expect(wrongWithNight(nights(old))).toEqual(none);
  expect(wrongWithNight(nights({ ran: false }, { ran: true }))).toEqual([]);
  expect(wrongWithNight(nights({ ran: false }, { ran: true, conclusion: "failure" }))[0]).toMatch(/"failure"/);
  // A red one that runs again doesn't let the green one before it speak.
  const now = { status: "in_progress", conclusion: null };
  expect(wrongWithNight(nights({ ...now, run_attempt: 2 }, { ran: true }))[0]).toMatch(/run again/);
  expect(wrongWithNight(nights({ ...now, run_attempt: 1 }, { ran: true }))).toEqual([]);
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
  const open = { number: 3, title: "Renamed by hand", body: "Red.\n\n<!-- sidegrid-night -->" };
  const [[, path, opened]] = written("failure");
  expect(path).toBe("repos/o/r/issues");
  expect(opened.title).toMatch(/^The night of .+ failed$/);
  expect(opened.body).toContain("FAILED  rust tests");
  expect(written("cancelled", open).map((one) => one[1])).toEqual(["repos/o/r/issues/3/comments"]);
  expect(written("success", open).map((one) => one[0])).toEqual(["POST", "PATCH"]);
  expect(written("success")).toEqual([]);
  // Another's issue is left alone, whatever its title.
  expect(written("success", { number: 4, title: "The night of 2 December failed" })).toEqual([]);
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
