import { beforeAll, expect, it } from "vitest";
import { cases, levels, now, scales, units } from "../../../tests/cases/formats.json";
import type { ValueChange, ValueFormat, WireUnits } from "../../formats/types";
import { chosen, format, joined, measureOf, typedOf, type Units, unchosen, untypedOf, type Way } from "./format";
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

/** The names of days and months are loaded with the first date, which took GitHub's machine longer than a test may take. */
beforeAll(() => void new Intl.DateTimeFormat("en-GB", { month: "short" }).format(0), 60_000);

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

it.each([
  [{ unit: "iB" }, 8 * 1024 ** 3, 2.5 * 1024 ** 3, 2.5, "GB"],
  [{ unit: "B" }, undefined, 12e9, 12, "GB"],
  [{ unit: "B/s" }, 3000, 50e6, 50, "MB/s"],
  [{ unit: "B/s", network: true }, 3e6, 50e6, 400, "Mbps"],
  [{ unit: "°C" }, 40, 80, 176, "°F"],
  [{ unit: "%" }, 40, 80, 80, "%"],
  [{ unit: "Hz" }, 4.2e9, 5e9, 5, "GHz"],
  [{ unit: "m" }, 3, 12, 12, "m"],
  [{ unit: "s" }, 7200, 5400, 1.5, "h"],
  [{ unit: "dB" }, -20, -12, -12, "dB"],
  [{}, 5, 8, 8, ""],
] as [Way, number | undefined, number, number, string][])(
  "a number of %o that is read as %s is typed in its unit: %s is %s %s",
  (way, now, value, typed, unit) => {
    const own = { ...units, temperature: "F", network: "bit/s" } as WireUnits;
    const measure = measureOf(now, way, own);
    expect(measure.unit).toBe(unit);
    expect(typedOf(value, way, own, measure)).toBe(typed);
    expect(untypedOf(typed, way, own, measure)).toBeCloseTo(value, 3);
  },
);
