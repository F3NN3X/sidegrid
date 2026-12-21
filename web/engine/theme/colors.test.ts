import { expect, it } from "vitest";
import cases from "../../../tests/cases/colors.json";
import type { Colors } from "../../formats/types";
import { type Nudge, nudges, type Palette, readOn, resolve } from "./colors";

interface Case {
  name: string;
  colors: Colors;
  readOn?: { background: string; need: 3 | 4.5; expect: Palette };
  expect: { colors: Palette; nudges: Nudge[] };
}

it.each(cases as unknown as Case[])("$name: as the checker works it out", (c) => {
  const colors = resolve(c.colors);
  expect(colors).toEqual(c.expect.colors);
  expect(nudges(colors)).toEqual(c.expect.nudges);
  if (c.readOn) expect(readOn(colors, c.readOn.background, c.readOn.need)).toEqual(c.readOn.expect);
});
