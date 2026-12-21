import { expect, it } from "vitest";
import { cases, levels, now, scales, units } from "../../../tests/cases/formats.json";
import type { ValueChange, WireUnits } from "../../formats/types";
import { format, joined, type Way } from "./format";
import { about, endsOf, type Info, manner, reading } from "./reading";

interface Case {
  /** A number, or a moment in the time of whoever runs this. */
  value: number | string;
  way: Way;
  units?: Partial<WireUnits>;
  is: string;
}

const moment = (value: number | string) => (typeof value === "string" ? new Date(value).getTime() : value);

it.each(cases as Case[])("$value as $way is $is", (c) => {
  const own = { ...units, ...c.units } as WireUnits;
  expect(joined(format(moment(c.value), c.way, own, moment(now)))).toBe(c.is);
});

it.each(levels as { value: unknown; info: Info; card?: ValueChange; is: string }[])(
  "$value of $info, on a card with $card, is $is",
  ({ value, info, card, is }) => {
    const how = manner(info, {}, card);
    const most = typeof value === "number" ? value * how.times : 0;
    const read = reading(value, how, { ends: endsOf(how, () => 0), around: about(0, most) }, units as WireUnits, 0);
    expect(read.state).toBe(is);
    expect(typeof read.text).toBe("string");
  },
);

it.each(scales)("what was read from $least to $most is on a scale of $is", ({ least, most, is }) => {
  expect(Object.values(about(least, most))).toEqual(is);
});
