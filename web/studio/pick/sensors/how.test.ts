import { expect, test } from "vitest";
import type { WireConnection, WireSensorProgram } from "../../../formats/types.ts";
import { howIs, isBeside } from "./how.ts";

const RUST: WireSensorProgram = {
  address: "http://127.0.0.1:39210",
  title: "Rust Panel 1.2",
  main: true,
  answers: true,
};
const OTHER = { address: "http://infopanel-2.localhost", title: "InfoPanel 2.0.0", main: false, answers: true };
const infopanel = { id: "ip", title: "InfoPanel 2", for: "infopanel", state: "ok" } as WireConnection;

test("the program that isn't the main one says how much of it is in use", () => {
  const chosen = RUST.address;
  const how = (programs: WireSensorProgram[], of: number) =>
    howIs("infopanel", { chosen, programs, infopanel, used: { "rust-panel": 0, infopanel: of } }).words;
  expect(how([RUST, OTHER], 0)).toBe("Running. You can choose its values for a card.");
  expect(how([RUST, OTHER], 3)).toBe("Also read: 3 values from it are in use.");
  expect(how([RUST], 3)).toBe("Not running. 3 values in use are empty.");
  expect(how([RUST], 1)).toBe("Not running. 1 value in use is empty.");
  // A test build of InfoPanel stands where Rust Panel would, and is only ever the main one.
  expect(isBeside({ ...RUST, main: false, title: "InfoPanel 1.4.0" })).toBe(false);
});

test("a key that InfoPanel refuses isn't called not running", () => {
  const say = "InfoPanel 2 rejected the saved key.";
  const how = (more: Partial<WireConnection>) =>
    howIs("infopanel", {
      ...{ chosen: RUST.address, programs: [RUST], used: { "rust-panel": 0, infopanel: 3 } },
      infopanel: { ...infopanel, state: "wrong", say, ...more },
    });
  expect(how({})).toEqual({ state: "bad", words: `${say} 3 values in use are empty.` });
  expect(how({ away: true }).words).toBe("Not running. 3 values in use are empty.");
});

test("Rust Panel of this PC is counted beside another one that is the main one", () => {
  const far = { ...RUST, address: "http://192.0.2.20:39210" };
  const how = (programs: WireSensorProgram[]) =>
    howIs("rust-panel", {
      ...{ chosen: programs[0]?.address, programs, state: { state: "ok" }, count: 5 },
      used: { "rust-panel": 3, infopanel: 0 },
    }).words;
  const gives = "Rust Panel 1.2 gives 5 readings, from 192.0.2.20:39210.";
  expect(how([far, { ...RUST, main: false }])).toBe(`${gives} From Rust Panel on this PC: 3 values in use.`);
  expect(how([far])).toBe(`${gives} From Rust Panel on this PC: 3 values in use are empty.`);
  expect(how([RUST])).toBe("Rust Panel 1.2 gives 5 readings.");
  expect(how([{ ...RUST, title: "InfoPanel 1.4.0" }])).toContain("3 values in use are empty.");
});
