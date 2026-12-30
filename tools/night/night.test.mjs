import { expect, test } from "vitest";
import { wrongWithNights } from "../release/gate.mjs";
import { tell } from "./issue.mjs";

const env = {
  GITHUB_REPOSITORY: "o/r",
  GITHUB_RUN_ID: "7",
  GITHUB_SERVER_URL: "https://github.com",
  GITHUB_SHA: "new",
};

/** GitHub with these runs, the newest first, one each night unless it says another day. */
const nights =
  (...runs) =>
  () => ({
    workflow_runs: runs.map((run, at) => ({
      status: "completed",
      conclusion: "success",
      html_url: `u${at}`,
      created_at: `2026-12-${30 - at}T00:23:00Z`,
      ...run,
    })),
  });
const NOON = new Date("2026-12-30T12:00:00Z");
const wrong = (...runs) => wrongWithNights("o/r", nights(...runs), NOON);
const on = (day) => ({ created_at: `2026-12-${day}T00:23:00Z` });
const RED = { conclusion: "failure" };

test("a finished version needs the last night to be green", () => {
  expect(wrong({}, RED)).toEqual([]);
  expect(wrong(RED, {})).toEqual([
    'o/r has no green night, and a finished version needs one: the one of 2026-12-30 says "failure", u0',
  ]);
  // Of two of one day the last one counts.
  expect(wrong(on(30), { ...on(30), ...RED })).toEqual([]);
  expect(wrong({ ...on(30), ...RED }, on(30))[0]).toMatch(/says "failure"/);
  // A red one that runs again doesn't let the green ones before it speak, and a new one says nothing yet.
  const now = { status: "in_progress", conclusion: null };
  expect(wrong({ ...now, run_attempt: 2 }, {})[0]).toMatch(/run again/);
  expect(wrong({ ...now, run_attempt: 1 }, {})).toEqual([]);
  expect(wrong({ ...now, run_attempt: 1 }, RED)[0]).toMatch(/says "failure"/);
});

test("the last night is one of today or yesterday", () => {
  expect(wrong(on(29))).toEqual([]);
  expect(wrong(on(28))[0]).toMatch(/: none has run on 2026-12-29$/);
  expect(wrong()[0]).toMatch(/: none has run on 2026-12-29$/);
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
