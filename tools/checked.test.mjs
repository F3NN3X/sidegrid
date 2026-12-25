import { expect, test } from "vitest";
import { isChecked } from "./checked.mjs";

const good = {
  path: ".github/workflows/check.yml",
  event: "pull_request",
  conclusion: "success",
  head_repository: { id: 1 },
  repository: { id: 1 },
};
const asked = (run) => (path) =>
  path.startsWith("actions/runs/") ? run : { artifacts: [{ workflow_run: { id: 7 } }] };

test("only a green check of a pull request of our own counts for main", () => {
  expect(isChecked("abc", asked(good))).toBe(true);
  expect(isChecked("abc", () => ({ artifacts: [] }))).toBe(false);
  for (const other of [
    { path: ".github/workflows/other.yml" },
    { event: "push" },
    { conclusion: "failure" },
    { conclusion: null },
    { head_repository: { id: 2 } },
    { head_repository: null },
  ])
    expect(isChecked("abc", asked({ ...good, ...other }))).toBe(false);
});
