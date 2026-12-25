import { expect, test } from "vitest";
import {
  BUILDS,
  compare,
  goesIn,
  hiddenBy,
  installerOf,
  LISTS,
  listsOf,
  newsOf,
  numbersOf,
  own,
  THIS,
  versionOf,
} from "./names.mjs";

test("nothing of InfoPanel Studio can be named", () => {
  for (const tag of [
    "v2.2026.1224",
    "v1.4.0",
    "updater-beta",
    "latest",
    "app-1.4.0",
    "app-2.0",
    "app-2.0.0",
    "app-2.2026.1224-rc.1",
    "app-2.2026.0105",
    "app-2.2026.231",
    "app-2.2026.1232",
    "x-app-2.2026.1224",
  ])
    expect(() => own(tag), tag).toThrow();
  for (const tag of [LISTS, "app-2.2026.1224"]) expect(() => own(tag, ["latest.json"])).toThrow();
  expect(() => own("app-2.2026.1224-beta.2", [installerOf("2.2026.1224-beta.1")])).toThrow();
  own(LISTS, ["beta.json", "stable.json"]);
  own("app-2.2026.1224-beta.1", [installerOf("2.2026.1224-beta.1")]);
  expect(versionOf("app-2.2026.1224-beta.1")).toBe("2.2026.1224-beta.1");
  expect(numbersOf(new Date(2027, 0, 5))).toBe("2.2027.105");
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
  expect(() => own("app-2.2026.1224", [`${other.installer}_2.2026.1224_x64-setup.exe`])).toThrow();
});

test("a list never goes backwards, and what can't be read isn't replaced", () => {
  const has = (version) => JSON.stringify({ version });
  expect(goesIn("2.2026.1224-beta.1", undefined)).toBe(true);
  expect(goesIn("2.2026.1224-beta.10", has("2.2026.1224-beta.9"))).toBe(true);
  expect(goesIn("2.2026.1224", has("2.2026.1224-beta.9"))).toBe(true);
  for (const [version, now] of [
    ["2.2026.1224-beta.9", "2.2026.1224-beta.9"],
    ["2.2026.1224-beta.9", "2.2026.1224-beta.10"],
    ["2.2026.1224-beta.9", "2.2026.1224"],
    ["2.2026.1225", "2.2027.105"],
  ])
    expect(goesIn(version, has(now)), `${version} ${now}`).toBe(false);
  for (const now of ["", "Not Found", "{}", "null", has("newest")])
    expect(() => goesIn("2.2026.1224", now), now).toThrow();
  expect(compare("2.2026.1224-alpha.9", "2.2026.1224-beta.1")).toBe(-1);
  expect(listsOf("2.2026.1224-beta.1")).toEqual(["beta.json"]);
});

test("a finished version can be put right while a newer beta is out", () => {
  const out = ["2.2026.1224-beta.1", "2.2026.1224", "2.2027.110-beta.1"];
  expect(hiddenBy("2.2026.1225", out)).toBe(undefined);
  expect(hiddenBy("2.2026.1225", [...out, "2.2027.110"])).toBe("2.2027.110");
  for (const beta of ["2.2026.1225-beta.1", "2.2027.105-beta.1"]) expect(hiddenBy(beta, out)).toBe("2.2027.110-beta.1");
  expect(hiddenBy("2.2027.110-beta.2", out)).toBe(undefined);
});

test("the news are the part of that version alone", () => {
  const log =
    "# What is new\n\n## Next\n\n- D\n\n## 2.2026.1224-beta.10, 22 December\n\n- C\n\n## 2.2026.1224-beta.1\n\n- A\n";
  expect(newsOf(log, "2.2026.1224-beta.10")).toBe("- C");
  expect(newsOf(log, "2.2026.1224-beta.1")).toBe("- A");
  expect(newsOf(log, "2.2026.1224")).toBe("");
});
