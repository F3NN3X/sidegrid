import { expect, it } from "vitest";
import type { WireText, WireUnits } from "../../formats/types";
import { Known } from "../values/known";
import type { Info } from "../values/reading";
import { wordsOf } from "./words";

const UNITS = { clock: "24" } as WireUnits;
const INFOS: [string, Info][] = [
  ["media.position", { unit: "s", format: "time", max: "media.length" } as Info],
  ["media.length", { unit: "s", format: "time" } as Info],
];
const AT = new Date(2026, 0, 2, 13, 45).getTime();

it("writes a text of the server's as a card would", () => {
  const all: Record<string, unknown> = { "media.position": 60, "media.length": 200 };
  const values = Object.entries(all).map(([name, value]) => ({ name, value })) as WireText["values"];
  const said = (template: string) =>
    wordsOf({ template, values }, new Known(new Map(INFOS), []), UNITS, AT + 60_000, AT);
  expect(said("{media.position of media.length}")).toBe("1:00 / 3:20");
  expect(said("{media.position:left} left")).toBe("2:20 left");
  expect(said("It is {now:clock}")).toBe("It is 13:45");
  expect(said("{media.position of media.gone}")).toBe("–");
});
