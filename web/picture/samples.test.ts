import { expect, test } from "vitest";
import { NOW, valuesOf } from "./samples";

test("the made-up week of the year is the one the made-up day is in", () => {
  const day = new Date(NOW);
  // As the calendar counts them, by ISO 8601: a week is of the year its Thursday is in.
  const thursday = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 3 - ((day.getDay() + 6) % 7));
  const week =
    Math.floor(Math.round((thursday.getTime() - new Date(thursday.getFullYear(), 0, 1).getTime()) / 86_400_000) / 7) +
    1;
  const made = valuesOf([{ values: { "calendar.week": { type: "number" } } }] as never, "usual", []);
  expect(made.get("calendar.week")).toBe(week);
});
