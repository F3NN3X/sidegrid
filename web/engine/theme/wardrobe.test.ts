import { afterEach, expect, it, vi } from "vitest";
import type { Theme, WireTheme } from "../../formats/types";
import type { FontFile, Source } from "../source";
import { type Wanted, Wardrobe } from "./wardrobe";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const theme: WireTheme = {
  version: "1",
  theme: {
    format: 1,
    title: "Mine",
    colors: { screen: "#000000", card: "#111111", text: "#eeeeee", accent: "#ff0000" },
    fonts: [
      { name: "body", file: "body.woff2" },
      { name: "digits", file: "digits.woff2" },
    ],
    styles: { number: { text: { font: "digits" } } },
  } as Theme,
  options: {},
  drawings: {},
  icons: {},
  effects: {},
  fonts: ["body.woff2", "digits.woff2"],
  images: [],
  left: [],
};

it("has the theme's own fonts for a chosen one that is gone, and that one again when it is put back", async () => {
  vi.useFakeTimers();
  class Sheet {
    cssRules: object[] = [];
    replaceSync() {}
    insertRule = () => this.cssRules.push({ style: { setProperty() {} }, cssRules: [] }) - 1;
  }
  class Font {
    load = async () => this;
  }
  vi.stubGlobal("CSSStyleSheet", Sheet);
  vi.stubGlobal("FontFace", Font);
  vi.stubGlobal("document", { fonts: new Set() });
  const read = async () => new Blob(["font"]);
  let library: string[] = [];
  const font = async (name: string): Promise<FontFile[]> =>
    library.includes(name) ? [{ file: `${name}.woff2`, weight: "400", slant: false, read }] : [];
  const source = { theme: async () => theme, themeFile: read, font } as unknown as Source;
  const wardrobe = new Wardrobe(source, () => {});
  const wanted: Wanted = {
    use: "mine/mine",
    font: "all",
    changes: { format: 1, theme: "mine/mine", styles: { number: { text: { font: "mine/part", weight: 700 } } } },
  };
  wardrobe.keep(wanted, [], undefined);
  const worn = () => {
    const outfit = wardrobe.outfit(wanted, undefined);
    const { families = new Map<string, string>(), whole } = outfit ?? {};
    return { body: families.get("body"), digits: families.get("digits"), number: whole?.styles.get("number")?.text };
  };

  await vi.advanceTimersByTimeAsync(100);
  const own = worn();
  expect(own.number).toMatchObject({ font: "digits", weight: 700 });
  expect(own.body).toContain("sidegrid-");
  expect(own.digits).not.toBe(own.body);

  library = ["all", "part"];
  await vi.advanceTimersByTimeAsync(60_100);
  const chosen = worn();
  expect(chosen.number).toMatchObject({ font: "mine/part", weight: 700 });
  expect(chosen.body).not.toBe(own.body);
  expect(chosen.digits).toBe(chosen.body);

  library = [];
  await vi.advanceTimersByTimeAsync(60_100);
  expect(worn()).toEqual(own);
  wardrobe.close();
});
