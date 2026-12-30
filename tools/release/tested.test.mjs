import { expect, test } from "vitest";
import { isFor, saidOf } from "./tested.mjs";

test("a finished version only counts as tested when all tests ran for it and passed", () => {
  const run = { status: "completed", conclusion: "success", html_url: "there" };
  const jobs =
    (...how) =>
    () =>
      how.map((conclusion, i) => ({ name: i ? "full / rust units" : "is", conclusion }));
  expect(saidOf([run], jobs("success", "success"))).toBe("");
  // Not there yet, or not done.
  expect(saidOf([], jobs())).toBe(undefined);
  expect(saidOf([{ ...run, status: "in_progress", conclusion: null }], jobs("success"))).toBe(undefined);
  // Red, left out, or only a part of it.
  expect(saidOf([{ ...run, conclusion: "failure" }], jobs("success", "failure"))).toMatch("failure");
  expect(saidOf([run], jobs("success"))).toMatch("left out");
  expect(
    saidOf([run], () => [
      { name: "is", conclusion: "success" },
      { name: "full", conclusion: "skipped" },
    ]),
  ).toMatch("left out");
  expect(saidOf([run], jobs("success", "success", "skipped"))).toMatch("left out");
});

test("the tests of a finished version run until it is released, and again for the commit it was released from", () => {
  expect(isFor("", "abc")).toBe(true);
  expect(isFor("abc\trefs/tags/app-2026.1231.1\n", "abc")).toBe(true);
  expect(isFor("def\trefs/tags/app-2026.1231.1\n", "abc")).toBe(false);
});
