import { expect, test } from "vitest";
import type { Widget } from "../../formats/types";
import { Known } from "../values/known";
import { Names } from "../values/names";
import type { Look } from "../values/readers";
import { Decisions } from "./decide";

const widget = {
  format: 1,
  title: "Limit",
  icon: "bolt",
  settings: [{ type: "number", id: "lasts", title: "Lasts", default: 5 }],
  my: { verdict: "" },
  decides: {
    verdict: {
      first: [
        { if: { value: "gpu.load", above: 90 }, say: "gpu" },
        { if: { value: "gpu.load", above: -1 }, say: "none" },
      ],
      lasts: "set.lasts",
    },
  },
} as Widget;

/** Goes on second by second with these loads, and gives what is remembered after each. */
function after(loads: (number | undefined)[], settings = {}): unknown[] {
  const my = new Map<string, unknown>(Object.entries(widget.my ?? {}));
  const names = Names.of(
    { id: "card", widget: "sidegrid/limit", settings },
    widget,
    new Known(new Map(), ["gpu.load"]),
    my,
  );
  const decisions = new Decisions(widget, names, my);
  return loads.map((load, second) => {
    const look = { live: () => load, own: () => {}, now: () => second * 1000 } as unknown as Look;
    for (const [id, word] of decisions.look(look)) my.set(id, word);
    return my.get("verdict");
  });
}

test("the first word is taken at once, and another one only when it has lasted", () => {
  expect(after([95, 50, 50, 95, 50, 50, 50, 50, 50, 50])).toEqual([...Array(9).fill("gpu"), "none"]);
});

test("without a time to last every word is taken at once, and nothing known is the start", () => {
  expect(after([undefined, 95, 50, undefined], { lasts: 0 })).toEqual(["", "gpu", "none", ""]);
});
