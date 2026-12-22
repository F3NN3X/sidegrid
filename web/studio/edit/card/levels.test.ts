// The levels a card takes over from its source say the same as those did, as the engine draws them.
import { expect, it } from "vitest";
import { endsOf, type Info, manner, reading } from "../../../engine/values/reading.ts";
import type { ValueChange } from "../../../formats/types.ts";
import { levelsOf, setLevel } from "./levels.ts";

const none = () => undefined;
const units = { temperature: "C", clock: 24 } as unknown as Parameters<typeof reading>[3];
function stateOf(value: number, info: Info, change: ValueChange) {
  const how = manner(info, {}, change);
  return reading(value, how, { ends: endsOf(how, none), around: { low: 0, high: 100 } }, units, 0).state;
}

const SOURCES: [string, Info, ValueChange][] = [
  ["a number", { unit: "°C", min: 20, max: 100, levels: "temp" }, {}],
  ["a number times something", { min: 0, max: 100, levels: { lit: 10, warning: 50 } }, { times: 1.8 }],
  ["a number turned round", { min: 0, max: 100, levels: { warning: 50, danger: 90 } }, { times: -2 }],
  ["one where low is bad", { min: 0, max: 100, levels: { warning: 20, danger: 5, low: true } }, { times: -1 }],
  ["a share", { unit: "iB", min: 0, max: 80, levels: "full" }, { times: 0.5 }],
  ["a share of the card's scale", { min: 0, max: 80, levels: "load" }, { min: 10, max: 60 }],
  ["per cent without an end", { unit: "%", max: "auto", levels: "load" }, {}],
];

it.each(SOURCES)("%s", (_, info, change) => {
  const levels = levelsOf(info, change);
  expect(levels).toBeDefined();
  for (let value = 0; value <= 100; value++)
    expect(stateOf(value, info, { ...change, levels }), `at ${value}`).toBe(stateOf(value, info, change));
});

it("copies no share of a scale without ends, and keeps the numbers of the card", () => {
  const info: Info = { min: 0, max: "mem.total", levels: "full" };
  expect(levelsOf(info, {})).toBeUndefined();
  const own = setLevel(info, {}, "warning", 12);
  expect(own).toEqual({ levels: { warning: 12 } });
  expect(levelsOf(info, { ...own, times: 5 })).toEqual({ warning: 12 });
  expect(setLevel(info, own, "warning", undefined)).toEqual({ levels: {} });
  expect(stateOf(100, { max: 100, levels: { danger: 1 } }, { levels: {} })).toBe("normal");
});
