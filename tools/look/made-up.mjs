// What several sections are looked at with. Everything in it is made up.
import { readFileSync } from "node:fs";

/** A name that is longer than there is room for. */
export const LONG = "The long one in the living room behind the big television set";
export const range = (count) => Array.from({ length: count }, (_, i) => i);

/** Where these words stand. */
export const text = (words) => (p) => p.getByText(words, { exact: true });
export const button = (p, name) => p.getByRole("button", { name, exact: true });

const PARTS = ["CPU", "GPU", "Memory", "Board", "Drive", "Network"];
const READINGS = [
  ["temperature", 54, "°C"],
  ["load", 23, "%"],
  ["power", 87.5, "W"],
  ["clock", 5120, "MHz"],
  ["fan", 1240, "RPM"],
];
const PC = new URL("../../crates/sidegrid-sources/tests/fixtures/pc-sensors.json", import.meta.url);
const more = Object.fromEntries(
  range(300).map((i) => {
    const part = `${PARTS[i % PARTS.length]} ${Math.floor(i / 30) + 1}`;
    const [reading, value, unit] = READINGS[i % READINGS.length];
    const name = i === 7 ? `${LONG}, ${reading}` : `${part} ${reading}`;
    return [`libre._made_${i}_up`, { name, value: value + (i % 9), unit }];
  }),
);
/** What the stand-in for the sensor program says: those of a PC that never was, and 300 more. */
export const sensors = { ...JSON.parse(readFileSync(PC, "utf8")).sensors, ...more };
