import { expect, test } from "vitest";
import { PACKAGES, wrongWithNights } from "../release/gate.mjs";
import { failedLines, tell } from "./issue.mjs";

const env = {
  GITHUB_REPOSITORY: "o/r",
  GITHUB_RUN_ID: "7",
  GITHUB_SERVER_URL: "https://github.com",
  GITHUB_SHA: "new",
};

/** GitHub with these runs, the newest first, one each night unless it says another day. */
const nights =
  (...runs) =>
  (path) => {
    const jobs = /runs\/(\d+)\/jobs/.exec(path);
    if (jobs)
      return { jobs: [{ conclusion: "success" }, { conclusion: runs[jobs[1]].isSkipped ? "skipped" : "success" }] };
    const since = /created=%3E%3D([\d-]+)/.exec(path)?.[1] ?? "";
    const all = runs.map((run, at) => ({
      id: at,
      status: "completed",
      conclusion: "success",
      html_url: `u${at}`,
      created_at: `2026-12-${30 - at}T00:23:00Z`,
      ...run,
    }));
    return { workflow_runs: all.filter((run) => run.created_at >= since) };
  };
const NOON = new Date("2026-12-30T12:00:00Z");
const wrong = (...runs) => wrongWithNights("o/r", nights(...runs), NOON, 5);

test("a finished version needs the last night to be green", () => {
  const one = (...runs) => wrongWithNights("o/r", nights(...runs), NOON);
  expect(one({}, { conclusion: "failure" })).toEqual([]);
  expect(one({ conclusion: "failure" }, {}, {})[0]).toMatch(/has 0 green nights /);
});

test("so many green nights in a row, when that is asked, and how many there are", () => {
  expect(wrong({}, {}, {}, {}, {})).toEqual([]);
  expect(wrong({}, {}, {}, {}, {}, { conclusion: "failure" })).toEqual([]);
  expect(wrong({}, {}, {}, {})).toEqual([
    "o/r has 4 green nights in a row, and a finished version needs 5: no earlier night has run",
  ]);
  expect(wrong({}, { conclusion: "failure" }, {}, {}, {}, {}, {})).toEqual([
    'o/r has 1 green night in a row, and a finished version needs 5: the one of 2026-12-29 says "failure", u1',
  ]);
  // Two of one day are one night, and the last one counts.
  const same = { created_at: "2026-12-30T00:20:00Z" };
  expect(wrong({}, same, same, same, same)[0]).toMatch(/has 1 green night /);
  expect(wrong({}, { ...same, conclusion: "failure" }, ...[29, 28, 27, 26].map(on))).toEqual([]);
  // InfoPanel Studio's nights had the same name.
  expect(wrong({}, {}, {}, {}, { created_at: "2026-12-20T23:35:27Z" })[0]).toMatch(/has 4 /);
  // A red one that runs again doesn't let the green ones before it speak, and a new one says nothing yet.
  const now = { status: "in_progress", conclusion: null };
  expect(wrong({ ...now, run_attempt: 2 }, {}, {}, {}, {}, {})[0]).toMatch(/run again/);
  expect(wrong({ ...now, run_attempt: 1 }, {}, {}, {}, {}, {})).toEqual([]);
});

const on = (day) => ({ created_at: `2026-12-${day}T00:23:00Z` });

test("the nights are on one day after the other, up to today or yesterday", () => {
  expect(wrong(...[29, 28, 27, 26, 25].map(on))).toEqual([]);
  expect(wrong(...[28, 27, 26, 25, 24].map(on))[0]).toMatch(/has 0 .+: none has run on 2026-12-29$/);
  expect(wrong(...[30, 29, 27, 26, 25, 24].map(on))[0]).toMatch(/has 2 .+: none has run on 2026-12-28$/);
});

test("a night of Sidegrid's that skipped its jobs doesn't count and doesn't end the row, and one of the packages counts", () => {
  const isSkipped = true;
  expect(wrong({}, { isSkipped }, {}, {}, {}, {})).toEqual([]);
  expect(wrong({}, { isSkipped }, { isSkipped }, { isSkipped }, { isSkipped })[0]).toMatch(/has 1 green night /);
  const all = nights({}, { isSkipped }, { isSkipped }, { isSkipped }, { isSkipped });
  for (const repo of PACKAGES) expect(wrongWithNights(repo, all, NOON, 5)).toEqual([]);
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
