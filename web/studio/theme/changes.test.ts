import { expect, test } from "vitest";
import type { Theme, ThemeChanges } from "../../formats/types.ts";
import {
  countOf,
  dropAll,
  dropWaiting,
  effectsOf,
  noChanges,
  setColor,
  setEffect,
  setOrnament,
  setStyle,
  waitsIn,
} from "./changes.ts";

const theme: Theme = {
  format: 1,
  title: "Ember",
  colors: { screen: "#101010", card: "#202020", text: "#f0f0f0", accent: "#ff8800", "my-brass": "#aa8844" },
  palettes: [{ id: "dusk", title: "Dusk", colors: { accent: "#8800ff" } }],
  fonts: [{ name: "head", file: "head.woff2", weight: "700" }],
  boxes: { paper: { corners: 8 } },
  styles: {
    card: { box: { use: "paper", decor: [{ name: "corner", at: "tl", x: 0, y: 0, w: 8, h: 8, fill: "accent" }] } },
  },
  effects: { grain: { strength: 0.1 }, own: [{ name: "Rain", file: "rain.js", layer: "over" }] },
};
const none = noChanges("mine/ember");
type Changes = ReturnType<typeof setColor>;
const all = (...changes: Changes[]) => changes.reduce<ThemeChanges>((doc, change) => change(doc) as ThemeChanges, none);

test("each change is kept in its place, and nothing is left where it was taken back", () => {
  const effects = effectsOf(theme);
  expect(effects).toEqual(["grain", "Rain"]);
  const doc = all(
    setColor("dusk", "accent", "#00ff00"),
    setStyle("card", "box", "pad", 20),
    setStyle("title", "text", "weight", 700),
    setEffect("Rain", false, effects),
    setOrnament("card/corner", false),
  );
  expect(doc).toEqual({
    ...none,
    colors: { dusk: { accent: "#00ff00" } },
    styles: { card: { box: { pad: 20 } }, title: { text: { weight: 700 } } },
    effects: { off: ["Rain"] },
    hide: ["card/corner"],
  });
  expect(countOf(doc)).toBe(5);
  const back = [
    setColor("dusk", "accent", undefined),
    setStyle("card", "box", "pad", undefined),
    setStyle("title", "text", "weight", undefined),
    setEffect("Rain", true, effects),
    setOrnament("card/corner", true),
  ];
  expect(back.reduce<ThemeChanges>((now, change) => change(now) as ThemeChanges, doc)).toEqual(none);
  expect(dropAll(doc)).toEqual(none);
});

test("one effect is switched on again when all of them were off", () => {
  const off: ThemeChanges = { ...none, effects: { off: "all" } };
  expect(setEffect("grain", true, effectsOf(theme))(off)?.effects).toEqual({ off: ["Rain"] });
});

test("what a newer theme no longer has waits, and goes alone when somebody says so", () => {
  const doc = all(
    setColor("", "accent", "#00ff00"),
    setColor("", "my-gone", "#00ff00"),
    setColor("dawn", "accent", "#00ff00"),
    setStyle("title", "text", "font", "old"),
    setStyle("label", "text", "font", "head"),
    setEffect("Snow", false, []),
    setEffect("grain", false, []),
    setOrnament("card/ribbon", false),
    setOrnament("card/corner", false),
  );
  const before = structuredClone(doc);
  const waits = waitsIn(doc, theme);
  expect(waits.map(({ what }) => what)).toEqual([
    "the colour “Gone”",
    "the colours of the palette “Dawn”",
    "the font “Old”",
    "the effect “Snow”",
    "the ornament “Ribbon”",
  ]);
  expect(doc).toEqual(before);
  const left = dropWaiting(waits)(doc);
  expect(left).toEqual({
    ...none,
    colors: { "": { accent: "#00ff00" } },
    styles: { label: { text: { font: "head" } } },
    effects: { off: ["grain"] },
    hide: ["card/corner"],
  });
  expect(waitsIn(left as ThemeChanges, theme)).toEqual([]);
});
