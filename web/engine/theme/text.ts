// How text looks, as CSS. How large it is stays with fit.ts: a theme only says how it is against the others.
import type { TextStyle } from "../../formats/types";
import { own } from "../own";
import { glowing, type Rules, shadowing } from "./box";
import type { Palette } from "./colors";
import { type Form, filling, type Pictures, paint, plainOf, within } from "./paint";

/** The CSS names of a theme's fonts, by the names it has for them. */
export type Families = ReadonlyMap<string, string>;

const CASES = { upper: "uppercase", lower: "lowercase", normal: "none" };
const LINES = ["solid", "double", "wavy", "dotted"];
export const MONO = 'ui-monospace, "Cascadia Mono", Consolas, monospace';

/** What is in front of the name of a font of the user's library, where a part was given one. */
export const OF_LIBRARY = "mine/";
/** The font by a theme's name for it. One that didn't come is the usual one. */
export const familyOf = (name: string, families: Families) =>
  families.get(name) ?? (name === "mono" ? MONO : families.get("body"));

/** Parts whose size is told against the text they stand in. */
const WITHIN = new Set(["number", "decimals"]);

interface Where {
  form: Form;
  palette: Palette;
  pictures?: Pictures;
  families: Families;
  part: string;
  /** It has a surface of its own, or is no text, so it is written in one colour. */
  isPlain: boolean;
}

/** The CSS of `text` for these of its fields. Shadows and glow are one property. A field that can't be drawn isn't there. */
export function textRules(
  text: TextStyle,
  fields: Iterable<string>,
  { form, palette, pictures, families, part, isPlain }: Where,
): Rules {
  const has = new Set(fields);
  const rules: Rules = {};
  const put = (name: string, value: string | undefined) => {
    if (value !== undefined) rules[name] = value;
  };
  if (has.has("fill") && text.fill) {
    const fill = filling(text.fill, form, palette, { pictures });
    const plain = plainOf(text.fill);
    if (fill && fill.images.length > 0 && !isPlain) {
      put("background-image", fill.images.map(([image]) => image).join(", "));
      put("background-clip", "text");
      put("color", fill.color);
      // Letters filled like this have no colour, so what is drawn in that has this one: the line of the focus.
      put("--ink", plain && paint(plain, form, palette));
    } else put("color", plain && paint(plain, form, palette));
  }
  if (has.has("font") && text.font) put("font-family", familyOf(text.font, families));
  if (has.has("weight")) put("font-weight", within(text.weight, 100, 900)?.toString());
  if (has.has("case") && text.case) put("text-transform", own(CASES, text.case));
  const spacing = has.has("spacing") ? within(text.spacing, -0.2, 2) : undefined;
  put("letter-spacing", spacing === undefined ? undefined : `${spacing}em`);
  if (has.has("slant")) put("font-style", text.slant ? "italic" : "normal");
  const scale = has.has("scale") ? within(text.scale, 0.4, 1.3) : undefined;
  if (scale !== undefined) {
    if (WITHIN.has(part)) put("font-size", `max(${scale}em, 11px)`);
    else put("--scale", String(scale));
  }
  if (has.has("outline") && text.outline) {
    const [color, width] = [paint(text.outline.color, "own", palette), within(text.outline.width, 0, 10)];
    if (color && width !== undefined) put("-webkit-text-stroke", `${width}px ${color}`);
    put("paint-order", "stroke fill");
  }
  if (has.has("shadow") || has.has("glow")) {
    // Text has no spread, and nothing falls into it.
    const falls = [text.shadow ?? []].flat().filter(({ inside }) => !inside);
    const flat = falls.map(({ x = 0, y = 0, blur = 0, color }) => {
      const sizes = [within(x, -200, 200), within(y, -200, 200), within(blur, 0, 200)];
      const found = paint(color, "own", palette);
      if (!found || sizes.includes(undefined)) return undefined;
      const [right, down, soft] = sizes as number[];
      return `${fallen(right)} ${fallen(down)} ${soft}px ${found}`;
    });
    const all = [...flat.filter((one) => one !== undefined), ...(glowing(text.glow, palette) ?? [])];
    put("text-shadow", all.join(", ") || "none");
  }
  if (has.has("underline")) {
    const { color, width, style = "solid" } = text.underline ?? {};
    const [found, thick] = [color && paint(color, form, palette), within(width, 0, 20)];
    put("text-decoration-line", text.underline ? "underline" : "none");
    put("text-decoration-style", LINES.includes(style) ? style : undefined);
    put("text-decoration-color", found || undefined);
    put("text-decoration-thickness", thick === undefined ? undefined : `${thick}px`);
  }
  return rules;
}

/** How far a shadow falls from its text, in em at most: under small letters it would fill them. */
const FALL = 0.08;
const fallen = (far: number) => {
  if (far === 0) return "0px";
  return far > 0 ? `min(${far}px, ${FALL}em)` : `max(${far}px, -${FALL}em)`;
};

const canvas = typeof OffscreenCanvas === "undefined" ? null : new OffscreenCanvas(1, 1).getContext("2d");
/** How wide a digit of the numbers in a gauge is, against their size. */
export function digitOf(text: TextStyle, families: Families): number {
  const family = familyOf(typeof text.font === "string" ? text.font : "body", families) ?? "system-ui";
  if (!canvas) return USUAL;
  canvas.font = `${within(text.weight, 100, 900) ?? 400} 100px ${family}`;
  const [digit, capital] = [canvas.measureText("0").width, canvas.measureText("H").actualBoundingBoxAscent];
  // Digits are made as high as those of the usual font: see elementRules in sheet.ts.
  return digit > 0 && capital > 0 ? (digit / 100) * (families.size > 0 ? 70 / capital : 1) : USUAL;
}
const USUAL = 0.6;

const FINE: Record<string, (text: TextStyle, palette: Palette) => boolean> = {
  font: ({ font }) => typeof font === "string",
  weight: ({ weight }) => within(weight, 100, 900) !== undefined,
  case: (text) => own(CASES, String(text.case)) !== undefined,
  spacing: ({ spacing }) => within(spacing, -0.2, 2) !== undefined,
  slant: ({ slant }) => typeof slant === "boolean",
  scale: ({ scale }) => within(scale, 0.4, 1.3) !== undefined,
  fill: ({ fill }, palette) => fill !== undefined && filling(fill, "text", palette) !== undefined,
  outline: ({ outline }, palette) =>
    paint(outline?.color, "own", palette) !== undefined && within(outline?.width, 0, 10) !== undefined,
  shadow: ({ shadow }, palette) => shadowing(shadow, palette) !== undefined,
  glow: ({ glow }, palette) => glowing(glow, palette) !== undefined,
  underline: ({ underline }, palette) =>
    underline === null ||
    (typeof underline === "object" && (!underline.color || paint(underline.color, "text", palette) !== undefined)),
};
/** Whether this field of the text is something that is known. */
export const isFineText = (text: TextStyle, field: string, palette: Palette) =>
  Object.hasOwn(FINE, field) && FINE[field](text, palette);
