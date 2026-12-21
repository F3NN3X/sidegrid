// How text looks, as CSS. How large it is stays with fit.ts: a theme only says how it is against the others.
import type { TextStyle } from "../../formats/types";
import { own } from "../own";
import { glowing, type Rules, shadowing } from "./box";
import type { Palette } from "./colors";
import { type Form, filling, paint, plainOf, within } from "./paint";

/** The CSS names of a theme's fonts, by the names it has for them. */
export type Families = ReadonlyMap<string, string>;

const CASES = { upper: "uppercase", lower: "lowercase", normal: "none" };
const LINES = ["solid", "double", "wavy", "dotted"];
export const MONO = 'ui-monospace, "Cascadia Mono", Consolas, monospace';

/** The font by a theme's name for it. One that didn't come is the usual one. */
export const familyOf = (name: string, families: Families) =>
  families.get(name) ?? (name === "mono" ? MONO : families.get("body"));

/** Parts whose size is told against the text they stand in. */
const WITHIN = new Set(["number", "decimals"]);

interface Where {
  form: Form;
  palette: Palette;
  families: Families;
  part: string;
  /** It has a surface of its own, or is no text, so it is written in one colour. */
  isPlain: boolean;
}

/** The CSS of `text` for these of its fields. Shadows and glow are one property. A field that can't be drawn isn't there. */
export function textRules(
  text: TextStyle,
  fields: Iterable<string>,
  { form, palette, families, part, isPlain }: Where,
): Rules {
  const has = new Set(fields);
  const rules: Rules = {};
  const put = (name: string, value: string | undefined) => {
    if (value !== undefined) rules[name] = value;
  };
  if (has.has("fill") && text.fill) {
    const fill = filling(text.fill, form, palette);
    const plain = plainOf(text.fill);
    if (fill && fill.images.length > 0 && !fill.isOdd && !isPlain) {
      put("background-image", fill.images.map(([image]) => image).join(", "));
      put("background-clip", "text");
      put("color", fill.color);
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
      return found && !sizes.includes(undefined) ? `${sizes.map((size) => `${size}px`).join(" ")} ${found}` : undefined;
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
