import { expect, test } from "vitest";
import {
  BUILDS,
  compare,
  goesIn,
  hiddenBy,
  installerOf,
  LISTS,
  listsOf,
  newerBeta,
  numbersOf,
  own,
  THIS,
  versionOf,
} from "./names.mjs";

test("nothing of InfoPanel Studio can be named", () => {
  for (const tag of [
    "v2026.1224.1",
    "v1.4.0",
    "updater-beta",
    "latest",
    "app-1.4.0",
    "app-2.0",
    "app-2.0.0",
    "app-2.2026.1224-beta.1",
    "app-2026.1224",
    "app-2026.1224.0",
    "app-2026.1224.1-rc.1",
    "app-2026.1224.1-stable",
    "app-2026.1224.1-beta.",
    "app-2026.0105.1",
    "app-2026.231.1",
    "app-2026.1232.1",
    "x-app-2026.1224.1",
  ])
    expect(() => own(tag), tag).toThrow();
  for (const tag of [LISTS, "app-2026.1224.1"]) expect(() => own(tag, ["latest.json"])).toThrow();
  expect(() => own("app-2026.1224.1-beta.2", [installerOf("2026.1224.1-beta.1")])).toThrow();
  own(LISTS, ["beta.json", "stable.json"]);
  own("app-2026.1224.1-beta.1", [installerOf("2026.1224.1-beta.1")]);
  expect(versionOf("app-2026.1224.1-beta.1")).toBe("2026.1224.1-beta.1");
  expect(versionOf("app-2026.1224.2-beta")).toBe("2026.1224.2-beta");
  expect(numbersOf(new Date(2027, 0, 5))).toBe("2027.105.1");
});

test("the preview and the real one share nothing that one of them would take from the other", () => {
  const { preview, real, trial } = BUILDS;
  for (const what of ["name", "program", "folder", "scripts", "installer", "site", "lists"])
    expect(new Set([preview[what], real[what], trial[what]]).size, what).toBe(3);
  expect(real.port).not.toBe(preview.port);
  // What each installed app looks for in a list begins like this.
  expect(`${preview.installer}_`.startsWith(`${real.installer}_`)).toBe(false);
  const [other] = [preview, real].filter((build) => build !== THIS);
  expect(() => own(other.lists, ["beta.json"])).toThrow();
  expect(() => own("app-2026.1224.1", [`${other.installer}_2026.1224.1_x64-setup.exe`])).toThrow();
});

test("a list never goes backwards, and what can't be read isn't replaced", () => {
  const has = (version) => JSON.stringify({ version });
  expect(goesIn("2026.1224.1-beta.1", undefined)).toBe(true);
  expect(goesIn("2026.1224.1-beta.10", has("2026.1224.1-beta.9"))).toBe(true);
  expect(goesIn("2026.1224.1", has("2026.1224.1-beta.9"))).toBe(true);
  for (const [version, now] of [
    ["2026.1224.1-beta.9", "2026.1224.1-beta.9"],
    ["2026.1224.1-beta.9", "2026.1224.1-beta.10"],
    ["2026.1224.1-beta.9", "2026.1224.1"],
    ["2026.1225.1", "2027.105.1"],
  ])
    expect(goesIn(version, has(now)), `${version} ${now}`).toBe(false);
  for (const now of ["", "Not Found", "{}", "null", has("newest")])
    expect(() => goesIn("2026.1224.1", now), now).toThrow();
  expect(compare("2026.1224.1-alpha.9", "2026.1224.1-beta.1")).toBe(-1);
  expect(listsOf("2026.1224.1-beta.1")).toEqual(["beta.json"]);
  expect(listsOf("2026.1224.1-beta")).toEqual(["beta.json"]);
  const inOrder = ["2026.1230.5", "2026.1230.6-beta", "2026.1230.6-beta.1", "2026.1230.6", "2026.1230.7-beta"];
  expect(inOrder.toReversed().toSorted(compare)).toEqual(inOrder);
});

test("a version is newer than the first betas, which had a 2 in front", () => {
  expect(goesIn("2026.1225.1-beta.1", JSON.stringify({ version: "2.2026.1225-beta.1" }))).toBe(true);
  expect(hiddenBy("2026.1225.1-beta.1", ["2.2026.1224-beta.2", "2.2026.1225-beta.1"])).toBe(undefined);
  expect(goesIn("2026.1225.2-beta.1", JSON.stringify({ version: "2026.1225.1" }))).toBe(true);
});

test("a finished version can be put right while a newer beta is out", () => {
  const out = ["2026.1224.1-beta.1", "2026.1224.1", "2027.110.1-beta.1"];
  expect(hiddenBy("2026.1225.1", out)).toBe(undefined);
  expect(hiddenBy("2026.1225.1", [...out, "2027.110.1"])).toBe("2027.110.1");
  for (const beta of ["2026.1225.1-beta.1", "2027.105.1-beta.1"]) expect(hiddenBy(beta, out)).toBe("2027.110.1-beta.1");
  expect(hiddenBy("2027.110.1-beta.2", out)).toBe(undefined);
});

test("a finished version that is older than the newest beta is noticed", () => {
  const out = ["2.2026.1225-beta.1", "2026.1228.10-beta.1", "2026.1228.9-beta.1", "2026.1224.1"];
  expect(newerBeta("2026.101.1", out)).toBe("2026.1228.10-beta.1");
  expect(newerBeta("2026.1228.9", out)).toBe("2026.1228.10-beta.1");
  for (const right of ["2026.1228.10", "2027.101.1", "2026.1224.2-beta.1"])
    expect(newerBeta(right, out)).toBe(undefined);
});
