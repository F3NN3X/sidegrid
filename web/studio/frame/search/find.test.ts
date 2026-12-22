import { expect, test } from "vitest";
import { finder, type Thing } from "./find.ts";

const thing = (kind: Thing["kind"], title: string, more?: string): Thing => ({
  id: title,
  kind,
  title,
  more,
  run: () => {},
});

const all = [
  thing("Value", "Disk temperature"),
  thing("Value", "Temperature of the CPU"),
  thing("Widget", "Attempts"),
  thing("Connection", "Connect Twitch"),
  thing("Page", "Morning", "Desk"),
];
const found = (asked: string) => finder(all)(asked).map(({ title }) => title);

test("a word at the start of a name comes first, then in it, and a few wrong letters don't matter", () => {
  expect(found("temp")).toEqual(["Temperature of the CPU", "Disk temperature", "Attempts"]);
  expect(found("connect twicth")).toEqual(["Connect Twitch"]);
  expect(found("temprature")[0]).toBe("Disk temperature");
  expect(found("desk")[0]).toBe("Morning");
  expect(found("zzz")).toEqual([]);
});
