import { expect, it } from "vitest";
import classic from "../../../builtin/themes/classic/theme.json";
import cases from "../../../tests/cases/recolored.json";
import type { Colors, Theme, WireTheme } from "../../formats/types";
import { resolve } from "./colors";
import { recolored, wholeOf } from "./whole";

interface Recolored {
  name: string;
  colors: Colors;
  over: Colors;
  lost: string[];
  expect: Record<string, string>;
}

const wire = (theme: Partial<Theme>): WireTheme => ({
  version: "1",
  theme: {
    format: 1,
    title: "Mine",
    colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#ff0000" },
    ...theme,
  },
  options: {},
  drawings: {},
  icons: {},
  effects: {},
  fonts: [],
  images: [],
  left: [],
});
const of = (theme: Partial<Theme>, more = {}) =>
  wholeOf({ classic: classic as unknown as Theme, theme: wire(theme), ...more });

it("keeps Classic's where a theme says what can't be drawn, and says so", () => {
  const { styles, said, palette } = of({
    colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "url(x)" },
    styles: { card: { box: { fill: "url(http://out.test/x)", corners: 4 } }, "card:hologram": { box: {} } },
  });
  expect(styles.get("card")?.box).toMatchObject({ fill: "card", corners: 4 });
  expect(palette.accent).toBe("#5aa9ff");
  expect(said).toEqual([
    "Unknown colour accent. Using Classic's colour.",
    "Unknown fill for card. Using Classic's setting.",
    'There is no part "card:hologram".',
  ]);
});

it.each(cases as unknown as Recolored[])("keeps the colour below where another one is none: $name", (one) => {
  const { colors, lost } = recolored(one.colors, one.over);
  expect(lost.sort()).toEqual(one.lost);
  expect(resolve(colors)).toMatchObject(one.expect);
});

it("says which of the user's colours is none, and draws on", () => {
  const colors = { "": { accent: "my-nothing", text: "danger" } };
  const { palette, said } = of({}, { changes: { format: 1, theme: "mine/mine", colors } });
  expect([palette.accent, palette.text]).toEqual(["#ff0000", palette.danger]);
  expect(said).toEqual(["Unknown colour accent. Using the theme default."]);
});
