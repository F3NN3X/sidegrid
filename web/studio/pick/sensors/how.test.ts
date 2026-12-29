import { expect, test } from "vitest";
import type { WireConnection, WireSensorProgram } from "../../../formats/types.ts";
import { howIs, isBeside, usedIn } from "./how.ts";

const RUST: WireSensorProgram = {
  address: "http://127.0.0.1:39210",
  title: "Rust Panel 1.2",
  main: true,
  answers: true,
};
const OTHER = { address: "http://infopanel-2.localhost", title: "InfoPanel 2.0.0", main: false, answers: true };
const infopanel = { id: "ip", title: "InfoPanel 2", for: "infopanel", state: "ok" } as WireConnection;

test("the program that isn't the main one says what the screens have of it", () => {
  const chosen = RUST.address;
  const how = (programs: WireSensorProgram[], of: number) =>
    howIs("infopanel", { chosen, programs, infopanel, used: { "rust-panel": 0, infopanel: of } }).words;
  expect(how([RUST, OTHER], 0)).toBe("Running. You can choose its values for a card.");
  expect(how([RUST, OTHER], 3)).toBe("Also read: 3 values on your screens.");
  expect(how([RUST], 3)).toBe("Not running. 3 values are empty.");
  expect(how([RUST], 1)).toBe("Not running. 1 value is empty.");
  // A test build of InfoPanel stands where Rust Panel would, and is only ever the main one.
  expect(isBeside({ ...RUST, main: false, title: "InfoPanel 1.4.0" })).toBe(false);
});

test("each value of a program is counted once, wherever it stands on a screen", () => {
  const cards = [
    "sensors-infopanel.libre.a",
    "{sensors-infopanel.libre.a|0} {sensors-infopanel.libre.b}",
    "sensors.libre.a",
  ];
  const screens = new Map([["mine/desk", { name: "mine/desk", version: "1", files: [], doc: { cards } as never }]]);
  expect(usedIn(screens as never)).toEqual({ "rust-panel": 0, infopanel: 2 });
});
