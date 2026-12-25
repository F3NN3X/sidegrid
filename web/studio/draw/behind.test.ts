import { expect, test } from "vitest";
import classic from "../../../builtin/themes/classic/theme.json";
import type { Theme } from "../../formats/types.ts";
import { clashes, colorsOf } from "./behind.ts";

const theme = classic as unknown as Theme;
const [dark, light] = [colorsOf(theme, undefined), colorsOf(theme, "light")];

test("a black background doesn't go with a light palette, and a picture or a colour of the theme goes with any", () => {
  const black = { color: "#000000" };
  expect(clashes(black, light)).toBe(true);
  expect(clashes(black, dark)).toBe(false);
  expect(clashes({ gradient: { from: "#ffffff", to: "#000000" } }, light)).toBe(true);
  expect(clashes({ ...black, picture: "images/hills.webp" }, light)).toBe(false);
  expect(clashes({ color: "screen" }, light)).toBe(false);
  expect(clashes(undefined, light)).toBe(false);
});

test("a background is as dark as it is seen, with what dims and tints it", () => {
  const white = { color: "#ffffff" };
  expect([clashes(white, dark), clashes(white, light)]).toEqual([true, false]);
  const dimmed = { ...white, dim: 90 };
  expect([clashes(dimmed, dark), clashes(dimmed, light)]).toEqual([false, true]);
  const tinted = { ...white, tint: { color: "#000000", by: 90 } };
  expect([clashes(tinted, dark), clashes(tinted, light)]).toEqual([false, true]);
});
