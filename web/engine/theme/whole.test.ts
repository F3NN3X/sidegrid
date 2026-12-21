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

it("lets what a theme says of a part hold where Classic only said where it stands", () => {
  const { styles } = of({ styles: { number: { text: { fill: "accent" } } } });
  expect(styles.get("number")?.text?.fill).toBe("accent");
  expect(styles.get("number:normal")?.text?.fill).toBeUndefined();
  expect(styles.get("number:danger")?.text?.fill).toBe("danger");
});

it("keeps Classic's where a theme says what can't be drawn, and says so", () => {
  const { styles, said, palette } = of({
    colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "url(x)" },
    styles: { card: { box: { fill: "url(http://out.test/x)", corners: 4 } }, "card:hologram": { box: {} } },
  });
  expect(styles.get("card")?.box).toMatchObject({ fill: "card", corners: 4 });
  expect(palette.accent).toBe("#5aa9ff");
  expect(said).toEqual([
    "The colour accent isn't known, so it is Classic's.",
    "The fill of card isn't known, so it is as Classic has it.",
    'There is no part "card:hologram".',
  ]);
});

it("takes along what was the accent when somebody changes it", () => {
  const theme = { colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#ff0000", lit: "#ff0000" } };
  const { palette } = of(theme, { changes: { format: 1, theme: "mine/mine", colors: { "": { accent: "#00ff00" } } } });
  expect([palette.accent, palette.lit]).toEqual(["#00ff00", "#00ff00"]);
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
  expect(said).toEqual(["Your colour accent isn't known here, so it is as the theme has it."]);
});
