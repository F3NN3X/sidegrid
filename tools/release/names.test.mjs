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
  own,
  THIS,
  versionOf,
} from "./names.mjs";

test("nothing of 1.x can be named", () => {
  for (const tag of [
    "v2.0.0",
    "v1.4.0",
    "updater-beta",
    "latest",
    "app-1.4.0",
    "app-2.0",
    "app-2.0.0-rc.1",
    "x-app-2.0.0",
  ])
    expect(() => own(tag), tag).toThrow();
  for (const tag of [LISTS, "app-2.0.0"]) expect(() => own(tag, ["latest.json"])).toThrow();
  expect(() => own("app-2.0.0-beta.2", [installerOf("2.0.0-beta.1")])).toThrow();
  own(LISTS, ["beta.json", "stable.json"]);
  own("app-2.0.0-beta.1", [installerOf("2.0.0-beta.1")]);
  expect(versionOf("app-2.0.0-beta.1")).toBe("2.0.0-beta.1");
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
  expect(() => own("app-2.0.0", [`${other.installer}_2.0.0_x64-setup.exe`])).toThrow();
});

test("a list never goes backwards, and what can't be read isn't replaced", () => {
  const has = (version) => JSON.stringify({ version });
  expect(goesIn("2.0.0-beta.1", undefined)).toBe(true);
  expect(goesIn("2.0.0-beta.10", has("2.0.0-beta.9"))).toBe(true);
  expect(goesIn("2.0.0", has("2.0.0-beta.9"))).toBe(true);
  for (const [version, now] of [
    ["2.0.0-beta.9", "2.0.0-beta.9"],
    ["2.0.0-beta.9", "2.0.0-beta.10"],
    ["2.0.0-beta.9", "2.0.0"],
    ["2.0.1", "2.1.0"],
  ])
    expect(goesIn(version, has(now)), `${version} ${now}`).toBe(false);
  for (const now of ["", "Not Found", "{}", "null", has("newest")]) expect(() => goesIn("2.0.0", now), now).toThrow();
  expect(compare("2.0.0-alpha.9", "2.0.0-beta.1")).toBe(-1);
  expect(listsOf("2.0.0-beta.1")).toEqual(["beta.json"]);
});

test("a finished version can be put right while a newer beta is out", () => {
  const out = ["2.0.0-beta.1", "2.0.0", "2.1.0-beta.1"];
  expect(hiddenBy("2.0.1", out)).toBe(undefined);
  expect(hiddenBy("2.0.1", [...out, "2.1.0"])).toBe("2.1.0");
  for (const beta of ["2.0.1-beta.1", "2.1.0-alpha.1"]) expect(hiddenBy(beta, out)).toBe("2.1.0-beta.1");
  expect(hiddenBy("2.1.0-beta.2", out)).toBe(undefined);
});

test("the news are the part of that version alone", () => {
  const log = "# What is new\n\n## Next\n\n- D\n\n## 2.0.0-beta.10, 22 December\n\n- C\n\n## 2.0.0-beta.1\n\n- A\n";
  expect(newsOf(log, "2.0.0-beta.10")).toBe("- C");
  expect(newsOf(log, "2.0.0-beta.1")).toBe("- A");
  expect(newsOf(log, "2.0.0")).toBe("");
});
