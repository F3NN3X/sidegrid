import { expect, it } from "vitest";
import { cases, levels, now, scales, units } from "../../../tests/cases/formats.json";
import type { ValueChange, ValueFormat, WireUnits } from "../../formats/types";
import { chosen, format, joined, type Units, unchosen, type Way } from "./format";
import { about, endsOf, type Info, manner, reading, undescribed } from "./reading";

interface Case {
  /** A number, or a moment in the time of whoever runs this. */
  value: number | string;
  way: Way;
  units?: Partial<WireUnits>;
  /** Left out: that of all of them. */
  now?: string;
  is: string;
}

const moment = (value: number | string) => (typeof value === "string" ? new Date(value).getTime() : value);

it.each(cases as Case[])("$value as $way is $is", (c) => {
  const own = { ...units, ...c.units } as WireUnits;
  expect(joined(format(moment(c.value), c.way, own, moment(c.now ?? now)))).toBe(c.is);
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

/** The hour before and after the clock is changed there, whatever the zone of the PC that runs this. */
it.each([
  ["Europe/Oslo", "2026-03-29T00:59:09Z", "01:59:09", "Sunday"],
  ["Europe/Oslo", "2026-03-29T01:00:09Z", "03:00:09", "Sunday"],
  ["Europe/Oslo", "2026-10-25T00:59:09Z", "02:59:09", "Sunday"],
  ["Europe/Oslo", "2026-10-25T01:00:09Z", "02:00:09", "Sunday"],
  ["Pacific/Auckland", "2026-10-24T12:00:09Z", "01:00:09", "Sunday"],
  ["Nowhere/Land", "2026-10-24T12:00:09Z", "–", "–"],
])("the time and the day in %s at %s are %s on %s", (zone, at, time, day) => {
  const there = { ...units, zone } as Units;
  const said = (way: ValueFormat) => format(moment(at), { type: "time", format: way }, there, moment(now))[0];
  expect([said("seconds"), said("weekday")]).toEqual([time, day]);
});

it("takes what is asked for as a date for a moment, before anybody has said what it is", () => {
  const how = (format: ValueFormat) => undescribed({ format }).type;
  expect([how("month"), how("until"), how("int")]).toEqual(["time", "time", undefined]);
  // A number has no type either, once somebody has described it.
  expect(manner({ unit: "s" }, { format: "clock" }).way.type).toBeUndefined();
});

it("gives a number typed in the chosen unit back in the value's own", () => {
  const other = { ...units, temperature: "F", wind: "km/h" } as WireUnits;
  expect(unchosen(185, "°C", other)).toBeCloseTo(85);
  for (const unit of ["°C", "m/s", "%"]) expect(unchosen(chosen(80, unit, other)[0], unit, other)).toBeCloseTo(80);
});
